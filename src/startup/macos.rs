use std::{
    collections::{HashMap, hash_map::DefaultHasher},
    ffi::OsStr,
    fs,
    hash::{Hash as _, Hasher as _},
    io::Cursor,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use super::{RuntimeStatus, StartupItem, StartupScope};

struct AppBundleInfo {
    name: Option<String>,
    icon: Option<PathBuf>,
}

/// Scans standard user and system-wide macOS LaunchAgent / LaunchDaemon directories.
pub fn scan_startup_items() -> Vec<StartupItem> {
    let user_disabled = read_launchctl_disabled_user();
    let system_disabled = read_launchctl_disabled_domain("system");
    let launchd_runtime = read_launchctl_list();
    let ps_processes = read_ps_processes();
    let home = std::env::var_os("HOME");
    let mut bundle_cache: HashMap<PathBuf, AppBundleInfo> = HashMap::new();

    let mut raw_items = Vec::new();

    if let Some(ref home_dir) = home {
        let user_agents = PathBuf::from(home_dir).join("Library/LaunchAgents");
        scan_dir(
            &user_agents,
            StartupScope::UserAgent,
            &user_disabled,
            &launchd_runtime,
            &ps_processes,
            home.as_deref(),
            &mut bundle_cache,
            &mut raw_items,
        );
    }

    scan_dir(
        Path::new("/Library/LaunchAgents"),
        StartupScope::GlobalAgent,
        &user_disabled,
        &launchd_runtime,
        &ps_processes,
        home.as_deref(),
        &mut bundle_cache,
        &mut raw_items,
    );
    scan_dir(
        Path::new("/Library/LaunchDaemons"),
        StartupScope::GlobalDaemon,
        &system_disabled,
        &launchd_runtime,
        &ps_processes,
        home.as_deref(),
        &mut bundle_cache,
        &mut raw_items,
    );

    raw_items.sort_by(|a, b| a.scope.cmp(&b.scope).then_with(|| a.label.cmp(&b.label)));
    raw_items
}

/// Enables or disables a macOS LaunchAgent / LaunchDaemon item.
pub fn set_item_enabled(item: &StartupItem, enable: bool) -> Result<(), String> {
    match item.scope {
        StartupScope::UserAgent => {
            update_local_plist_disabled(&item.path, !enable)?;
            let uid = current_uid()?;
            let domain = format!("gui/{uid}");
            apply_launchctl(&domain, &item.label, &item.path, enable)?;
            Ok(())
        }
        StartupScope::GlobalAgent => {
            let cmd = plist_buddy_disabled_cmd(&item.path, !enable);
            run_osascript_admin(&cmd)?;
            let uid = current_uid()?;
            let domain = format!("gui/{uid}");
            apply_launchctl(&domain, &item.label, &item.path, enable)?;
            Ok(())
        }
        StartupScope::GlobalDaemon => {
            let plist_cmd = plist_buddy_disabled_cmd(&item.path, !enable);
            let launchctl_cmd = launchctl_shell_cmd("system", &item.label, &item.path, enable);
            let full_cmd = format!("{plist_cmd} && {launchctl_cmd}");
            run_osascript_admin(&full_cmd)?;
            Ok(())
        }
    }
}

/// Unloads/disables and deletes or trashes a macOS LaunchAgent / LaunchDaemon `.plist`.
pub fn remove_item(item: &StartupItem) -> Result<(), String> {
    match item.scope {
        StartupScope::UserAgent => {
            if let Ok(uid) = current_uid() {
                let domain = format!("gui/{uid}");
                best_effort_stop_launchctl(&domain, &item.label, &item.path);
            }
            move_to_trash_or_remove(&item.path)
        }
        StartupScope::GlobalAgent => {
            let q_path = shell_quote(&item.path.to_string_lossy());
            let rm_cmd = format!("/bin/rm -f {q_path}");
            run_osascript_admin(&rm_cmd)?;
            if let Ok(uid) = current_uid() {
                let domain = format!("gui/{uid}");
                best_effort_stop_launchctl(&domain, &item.label, &item.path);
            }
            Ok(())
        }
        StartupScope::GlobalDaemon => {
            let q_path = shell_quote(&item.path.to_string_lossy());
            let target = shell_quote(&format!("system/{}", item.label));
            let cmd = format!(
                "(/bin/launchctl disable {target} >/dev/null 2>&1 || true) && (/bin/launchctl bootout system {q_path} >/dev/null 2>&1 || true) && /bin/rm -f {q_path}"
            );
            run_osascript_admin(&cmd)
        }
    }
}

/// Reveals a file or bundle in macOS Finder (`open -R`).
pub fn reveal_in_finder(path: &Path) -> Result<(), String> {
    let output = Command::new("/usr/bin/open")
        .arg("-R")
        .arg(path)
        .output()
        .map_err(|err| format!("Failed to open Finder: {err}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            format!("open -R failed with status {}", output.status)
        } else {
            stderr
        })
    }
}

/// Reads a `.plist` file as formatted XML text (converts binary plists transparently).
pub fn read_plist_preview(path: &Path) -> Result<String, String> {
    let raw = fs::read(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
    if !raw.starts_with(b"bplist")
        && let Ok(text) = String::from_utf8(raw.clone())
    {
        return Ok(text);
    }

    let value = plist::Value::from_reader(Cursor::new(&raw))
        .map_err(|err| format!("Failed to parse {}: {err}", path.display()))?;
    let mut xml_bytes = Vec::new();
    value
        .to_writer_xml(&mut xml_bytes)
        .map_err(|err| format!("Failed to format plist XML: {err}"))?;
    String::from_utf8(xml_bytes).map_err(|err| format!("Invalid UTF-8 XML: {err}"))
}

#[allow(clippy::too_many_arguments)]
fn scan_dir(
    dir: &Path,
    scope: StartupScope,
    disabled_overrides: &HashMap<String, bool>,
    launchd_runtime: &HashMap<String, RuntimeStatus>,
    ps_processes: &[(u32, String)],
    home: Option<&OsStr>,
    bundle_cache: &mut HashMap<PathBuf, AppBundleInfo>,
    out: &mut Vec<StartupItem>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("plist") {
            continue;
        }
        if let Some(mut item) = parse_plist_file(&path, scope, disabled_overrides, home) {
            if let Some(exe) = item.executable.as_deref() {
                let resolved_exe = resolve_path(exe, home);
                if let Some(bundle) = resolved_exe.as_deref().and_then(find_outermost_app_bundle) {
                    let info = bundle_cache
                        .entry(bundle.clone())
                        .or_insert_with(|| load_app_bundle_info(&bundle));
                    item.app_name = info.name.clone();
                    item.app_icon = info.icon.clone();
                }
            }
            item.runtime_status = resolve_runtime_status(
                &item.label,
                item.executable.as_deref(),
                home,
                launchd_runtime,
                ps_processes,
            );
            out.push(item);
        }
    }
}

fn parse_plist_file(
    path: &Path,
    scope: StartupScope,
    disabled_overrides: &HashMap<String, bool>,
    home: Option<&OsStr>,
) -> Option<StartupItem> {
    let value = plist::Value::from_file(path).ok()?;
    parse_plist_value(path, scope, &value, disabled_overrides, home)
}

fn parse_plist_value(
    path: &Path,
    scope: StartupScope,
    value: &plist::Value,
    disabled_overrides: &HashMap<String, bool>,
    home: Option<&OsStr>,
) -> Option<StartupItem> {
    let dict = value.as_dictionary()?;

    let fallback_label = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("unknown")
        .to_string();

    let label = dict
        .get("Label")
        .and_then(|v| v.as_string())
        .map(str::to_string)
        .unwrap_or(fallback_label);

    let executable = extract_executable(dict);
    let program = extract_program(dict);
    let target_missing = check_target_missing(executable.as_deref(), home);
    let run_at_load = dict
        .get("RunAtLoad")
        .and_then(|v| v.as_boolean())
        .unwrap_or(false);
    let plist_disabled = dict
        .get("Disabled")
        .and_then(|v| v.as_boolean())
        .unwrap_or(false);

    // `launchctl` disabled overrides take precedence over the plist's `Disabled` key.
    let is_disabled = disabled_overrides
        .get(&label)
        .copied()
        .unwrap_or(plist_disabled);

    Some(StartupItem {
        id: path.to_string_lossy().into_owned(),
        label,
        app_name: None,
        app_icon: None,
        executable,
        program,
        path: path.to_path_buf(),
        scope,
        enabled: !is_disabled,
        run_at_load,
        target_missing,
        runtime_status: RuntimeStatus::Unknown,
    })
}

fn extract_executable(dict: &plist::Dictionary) -> Option<String> {
    if let Some(program) = dict.get("Program").and_then(|v| v.as_string()) {
        return Some(program.to_string());
    }

    dict.get("ProgramArguments")?
        .as_array()?
        .first()?
        .as_string()
        .map(str::to_string)
}

fn extract_program(dict: &plist::Dictionary) -> Option<String> {
    if let Some(program) = dict.get("Program").and_then(|v| v.as_string()) {
        return Some(program.to_string());
    }

    let args = dict.get("ProgramArguments")?.as_array()?;
    let parts: Vec<&str> = args.iter().filter_map(|v| v.as_string()).collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

fn resolve_path(raw: &str, home: Option<&OsStr>) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(rest) = trimmed.strip_prefix("~/") {
        let home_dir = home?;
        Some(PathBuf::from(home_dir).join(rest))
    } else if trimmed.starts_with('/') {
        Some(PathBuf::from(trimmed))
    } else {
        None
    }
}

fn check_target_missing(executable: Option<&str>, home: Option<&OsStr>) -> bool {
    let Some(resolved) = executable.and_then(|raw| resolve_path(raw, home)) else {
        // Non-absolute command names rely on PATH resolution; avoid false positives.
        return false;
    };

    // Only flag as missing when the OS confirms the path does not exist (ignore EACCES).
    matches!(resolved.try_exists(), Ok(false))
}

fn find_outermost_app_bundle(path: &Path) -> Option<PathBuf> {
    let mut outermost: Option<PathBuf> = None;
    for ancestor in path.ancestors() {
        if ancestor.extension().and_then(|e| e.to_str()) == Some("app") {
            outermost = Some(ancestor.to_path_buf());
        }
    }
    outermost
}

fn load_app_bundle_info(bundle: &Path) -> AppBundleInfo {
    let fallback_name = bundle
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_string);

    let info_plist = bundle.join("Contents/Info.plist");
    let Ok(value) = plist::Value::from_file(&info_plist) else {
        return AppBundleInfo {
            name: fallback_name,
            icon: None,
        };
    };

    let Some(dict) = value.as_dictionary() else {
        return AppBundleInfo {
            name: fallback_name,
            icon: None,
        };
    };

    let name = dict
        .get("CFBundleDisplayName")
        .or_else(|| dict.get("CFBundleName"))
        .and_then(|v| v.as_string())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or(fallback_name);

    let icns_path = find_bundle_icns(bundle, dict);
    let icon = icns_path.and_then(|icns| convert_icns_to_cached_png(bundle, &icns));

    AppBundleInfo { name, icon }
}

fn find_bundle_icns(bundle: &Path, dict: &plist::Dictionary) -> Option<PathBuf> {
    let resources_dir = bundle.join("Contents/Resources");
    if let Some(icon_file) = dict.get("CFBundleIconFile").and_then(|v| v.as_string()) {
        let trimmed = icon_file.trim();
        if !trimmed.is_empty() {
            let direct = resources_dir.join(trimmed);
            if direct.is_file() {
                return Some(direct);
            }
            let with_ext = resources_dir.join(format!("{trimmed}.icns"));
            if with_ext.is_file() {
                return Some(with_ext);
            }
        }
    }

    let entries = fs::read_dir(&resources_dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) == Some("icns") && p.is_file() {
            return Some(p);
        }
    }
    None
}

fn convert_icns_to_cached_png(bundle: &Path, icns: &Path) -> Option<PathBuf> {
    let cache_dir = std::env::temp_dir().join("launch-switch-icons");
    fs::create_dir_all(&cache_dir).ok()?;

    let mut hasher = DefaultHasher::new();
    bundle.hash(&mut hasher);
    icns.hash(&mut hasher);
    let dest = cache_dir.join(format!("{:016x}.png", hasher.finish()));

    if dest.is_file() {
        return Some(dest);
    }

    let output = Command::new("/usr/bin/sips")
        .args(["-z", "64", "64", "-s", "format", "png"])
        .arg(icns)
        .arg("--out")
        .arg(&dest)
        .output()
        .ok()?;

    if output.status.success() && dest.is_file() {
        Some(dest)
    } else {
        None
    }
}

fn resolve_runtime_status(
    label: &str,
    executable: Option<&str>,
    home: Option<&OsStr>,
    launchd_runtime: &HashMap<String, RuntimeStatus>,
    ps_processes: &[(u32, String)],
) -> RuntimeStatus {
    if let Some(status) = launchd_runtime.get(label) {
        return *status;
    }

    if let Some(resolved_exe) = executable.and_then(|raw| resolve_path(raw, home)) {
        let exe_str = resolved_exe.to_string_lossy();
        for (pid, cmdline) in ps_processes {
            if cmdline == exe_str.as_ref()
                || cmdline
                    .strip_prefix(exe_str.as_ref())
                    .is_some_and(|rest| rest.starts_with(char::is_whitespace))
            {
                return RuntimeStatus::Running { pid: *pid };
            }
        }
    }

    RuntimeStatus::Unknown
}

fn read_launchctl_list() -> HashMap<String, RuntimeStatus> {
    let Ok(output) = Command::new("/bin/launchctl").arg("list").output() else {
        return HashMap::new();
    };
    if !output.status.success() {
        return HashMap::new();
    }
    parse_launchctl_list(&String::from_utf8_lossy(&output.stdout))
}

fn parse_launchctl_list(text: &str) -> HashMap<String, RuntimeStatus> {
    let mut map = HashMap::new();
    for line in text.lines() {
        let mut parts = line.splitn(3, '\t');
        let (Some(pid_col), Some(status_col), Some(label_col)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let label = label_col.trim();
        if label.is_empty() || label == "Label" {
            continue;
        }
        let status = if let Ok(pid) = pid_col.trim().parse::<u32>() {
            RuntimeStatus::Running { pid }
        } else if let Ok(code) = status_col.trim().parse::<i32>() {
            if code == 0 {
                RuntimeStatus::Stopped
            } else {
                RuntimeStatus::Exited { code }
            }
        } else {
            RuntimeStatus::Stopped
        };
        map.insert(label.to_string(), status);
    }
    map
}

fn read_ps_processes() -> Vec<(u32, String)> {
    let Ok(output) = Command::new("/bin/ps")
        .args(["-axo", "pid=,args="])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    parse_ps_processes(&String::from_utf8_lossy(&output.stdout))
}

fn parse_ps_processes(text: &str) -> Vec<(u32, String)> {
    let mut list = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let Some((pid_str, args)) = trimmed.split_once(char::is_whitespace) else {
            continue;
        };
        if let Ok(pid) = pid_str.parse::<u32>() {
            list.push((pid, args.trim().to_string()));
        }
    }
    list
}

fn move_to_trash_or_remove(path: &Path) -> Result<(), String> {
    if let Some(home) = std::env::var_os("HOME") {
        let trash_dir = PathBuf::from(home).join(".Trash");
        if trash_dir.is_dir() {
            let dest = unique_trash_destination(&trash_dir, path);
            if fs::rename(path, &dest).is_ok() {
                return Ok(());
            }
        }
    }

    fs::remove_file(path).map_err(|err| format!("Failed to remove {}: {err}", path.display()))
}

fn unique_trash_destination(trash_dir: &Path, src: &Path) -> PathBuf {
    let file_name = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("removed.plist");
    let candidate = trash_dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }

    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("removed");
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("plist");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    trash_dir.join(format!("{stem}-{stamp}.{ext}"))
}

fn best_effort_stop_launchctl(domain: &str, label: &str, path: &Path) {
    let target = format!("{domain}/{label}");
    let _ = Command::new("/bin/launchctl")
        .args(["disable", &target])
        .output();
    let path_str = path.to_string_lossy();
    let _ = Command::new("/bin/launchctl")
        .args(["bootout", domain, path_str.as_ref()])
        .output();
}

fn update_local_plist_disabled(path: &Path, disabled: bool) -> Result<(), String> {
    let raw = fs::read(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
    let is_binary = raw.starts_with(b"bplist");
    let updated = set_plist_disabled_bytes(&raw, disabled, is_binary)?;
    fs::write(path, updated).map_err(|err| format!("Failed to write {}: {err}", path.display()))
}

fn set_plist_disabled_bytes(
    raw: &[u8],
    disabled: bool,
    write_binary: bool,
) -> Result<Vec<u8>, String> {
    let mut value =
        plist::Value::from_reader(Cursor::new(raw)).map_err(|err| format!("Invalid plist: {err}"))?;
    let dict = value
        .as_dictionary_mut()
        .ok_or_else(|| "Plist root is not a dictionary".to_string())?;
    dict.insert("Disabled".to_string(), plist::Value::Boolean(disabled));

    let mut out = Vec::new();
    if write_binary {
        value
            .to_writer_binary(&mut out)
            .map_err(|err| format!("Failed to encode binary plist: {err}"))?;
    } else {
        value
            .to_writer_xml(&mut out)
            .map_err(|err| format!("Failed to encode XML plist: {err}"))?;
    }
    Ok(out)
}

fn plist_buddy_disabled_cmd(path: &Path, disabled: bool) -> String {
    let q_path = shell_quote(&path.to_string_lossy());
    if disabled {
        format!(
            "(/usr/libexec/PlistBuddy -c 'Set :Disabled true' {q_path} >/dev/null 2>&1 || /usr/libexec/PlistBuddy -c 'Add :Disabled bool true' {q_path})"
        )
    } else {
        format!(
            "if /usr/libexec/PlistBuddy -c 'Print :Disabled' {q_path} >/dev/null 2>&1; then /usr/libexec/PlistBuddy -c 'Set :Disabled false' {q_path}; fi"
        )
    }
}

fn launchctl_shell_cmd(domain: &str, label: &str, path: &Path, enable: bool) -> String {
    let target = shell_quote(&format!("{domain}/{label}"));
    let q_domain = shell_quote(domain);
    let q_path = shell_quote(&path.to_string_lossy());
    if enable {
        format!(
            "/bin/launchctl enable {target} && (/bin/launchctl bootstrap {q_domain} {q_path} >/dev/null 2>&1 || true)"
        )
    } else {
        format!(
            "/bin/launchctl disable {target} && (/bin/launchctl bootout {q_domain} {q_path} >/dev/null 2>&1 || true)"
        )
    }
}

fn apply_launchctl(domain: &str, label: &str, path: &Path, enable: bool) -> Result<(), String> {
    let subcmd = if enable { "enable" } else { "disable" };
    let target = format!("{domain}/{label}");
    let output = Command::new("/bin/launchctl")
        .args([subcmd, &target])
        .output()
        .map_err(|err| format!("Failed to run launchctl {subcmd}: {err}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("launchctl {subcmd} failed with status {}", output.status)
        } else {
            stderr
        });
    }

    // Best-effort live start/stop; a service may already be loaded or unloaded.
    let live_cmd = if enable { "bootstrap" } else { "bootout" };
    let path_str = path.to_string_lossy();
    let _ = Command::new("/bin/launchctl")
        .args([live_cmd, domain, path_str.as_ref()])
        .output();

    Ok(())
}

fn run_osascript_admin(shell_cmd: &str) -> Result<(), String> {
    let escaped = applescript_escape(shell_cmd);
    let script = format!("do shell script \"{escaped}\" with administrator privileges");
    let output = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .map_err(|err| format!("Failed to invoke osascript: {err}"))?;

    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if stderr.contains("-128") || stderr.to_ascii_lowercase().contains("user canceled") {
        return Err("Authorization canceled by user.".to_string());
    }

    Err(if stderr.is_empty() {
        format!("Administrator command failed with status {}", output.status)
    } else {
        stderr
    })
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

fn applescript_escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn current_uid() -> Result<String, String> {
    let output = Command::new("id")
        .arg("-u")
        .output()
        .map_err(|err| format!("Failed to read user UID: {err}"))?;
    if !output.status.success() {
        return Err("Failed to determine user UID".to_string());
    }
    let uid = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if uid.is_empty() {
        return Err("Empty user UID returned by id -u".to_string());
    }
    Ok(uid)
}

fn read_launchctl_disabled_user() -> HashMap<String, bool> {
    let Ok(uid) = current_uid() else {
        return HashMap::new();
    };
    read_launchctl_disabled_domain(&format!("gui/{uid}"))
}

fn read_launchctl_disabled_domain(domain: &str) -> HashMap<String, bool> {
    let Ok(output) = Command::new("/bin/launchctl")
        .args(["print-disabled", domain])
        .output()
    else {
        return HashMap::new();
    };

    if !output.status.success() {
        return HashMap::new();
    }

    parse_launchctl_disabled(&String::from_utf8_lossy(&output.stdout))
}

fn parse_launchctl_disabled(text: &str) -> HashMap<String, bool> {
    let mut map = HashMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        let Some((raw_key, raw_val)) = trimmed.split_once("=>") else {
            continue;
        };
        let key = raw_key.trim().trim_matches('"');
        if key.is_empty() {
            continue;
        }
        match raw_val.trim() {
            "disabled" => {
                map.insert(key.to_string(), true);
            }
            "enabled" => {
                map.insert(key.to_string(), false);
            }
            _ => {}
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plist_program_and_disabled_override() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
        <plist version="1.0">
        <dict>
            <key>Label</key>
            <string>com.example.agent</string>
            <key>ProgramArguments</key>
            <array>
                <string>/usr/local/bin/example</string>
                <string>--daemon</string>
            </array>
            <key>RunAtLoad</key>
            <true/>
            <key>Disabled</key>
            <false/>
        </dict>
        </plist>"#;

        let value = plist::Value::from_reader(Cursor::new(xml.as_bytes())).unwrap();
        let mut overrides = HashMap::new();
        overrides.insert("com.example.agent".to_string(), true);

        let item = parse_plist_value(
            Path::new("/Users/test/Library/LaunchAgents/com.example.agent.plist"),
            StartupScope::UserAgent,
            &value,
            &overrides,
            None,
        )
        .unwrap();

        assert_eq!(item.label, "com.example.agent");
        assert_eq!(item.executable.as_deref(), Some("/usr/local/bin/example"));
        assert_eq!(
            item.program.as_deref(),
            Some("/usr/local/bin/example --daemon")
        );
        assert!(item.run_at_load);
        assert!(!item.enabled);
        assert!(item.target_missing);
    }

    #[test]
    fn finds_outermost_app_bundle() {
        let p = Path::new("/Applications/Outer.app/Contents/Helpers/Inner.app/Contents/MacOS/Inner");
        assert_eq!(
            find_outermost_app_bundle(p),
            Some(PathBuf::from("/Applications/Outer.app"))
        );
        assert_eq!(
            find_outermost_app_bundle(Path::new("/usr/local/bin/daemon")),
            None
        );
    }

    #[test]
    fn parses_launchctl_list_and_ps_runtime_status() {
        let list_out = "PID\tStatus\tLabel\n1234\t0\tcom.example.running\n-\t0\tcom.example.stopped\n-\t78\tcom.example.crashed\n";
        let launchd = parse_launchctl_list(list_out);
        assert_eq!(
            launchd.get("com.example.running"),
            Some(&RuntimeStatus::Running { pid: 1234 })
        );
        assert_eq!(launchd.get("com.example.stopped"), Some(&RuntimeStatus::Stopped));
        assert_eq!(
            launchd.get("com.example.crashed"),
            Some(&RuntimeStatus::Exited { code: 78 })
        );

        let ps_out = "  4201 /Library/Daemon/helper --daemon\n  999 /bin/zsh\n";
        let procs = parse_ps_processes(ps_out);
        assert_eq!(
            resolve_runtime_status(
                "com.daemon.helper",
                Some("/Library/Daemon/helper"),
                None,
                &launchd,
                &procs
            ),
            RuntimeStatus::Running { pid: 4201 }
        );
    }

    #[test]
    fn checks_target_missing_without_false_positives() {
        assert!(!check_target_missing(None, None));
        assert!(!check_target_missing(Some("relative-tool"), None));
        assert!(!check_target_missing(Some("/bin/sh"), None));
        assert!(check_target_missing(
            Some("/nonexistent/launch-switch-test-app/Contents/MacOS/App"),
            None
        ));
    }

    #[test]
    fn updates_plist_disabled_key_and_preserves_other_fields() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
        <plist version="1.0">
        <dict>
            <key>Label</key>
            <string>com.example.agent</string>
            <key>RunAtLoad</key>
            <true/>
        </dict>
        </plist>"#;

        let updated = set_plist_disabled_bytes(xml.as_bytes(), true, false).unwrap();
        let reparsed = plist::Value::from_reader(Cursor::new(&updated)).unwrap();
        let dict = reparsed.as_dictionary().unwrap();
        assert_eq!(dict.get("Disabled").and_then(|v| v.as_boolean()), Some(true));
        assert_eq!(dict.get("RunAtLoad").and_then(|v| v.as_boolean()), Some(true));

        let re_enabled = set_plist_disabled_bytes(&updated, false, false).unwrap();
        let reparsed2 = plist::Value::from_reader(Cursor::new(&re_enabled)).unwrap();
        assert_eq!(
            reparsed2
                .as_dictionary()
                .unwrap()
                .get("Disabled")
                .and_then(|v| v.as_boolean()),
            Some(false)
        );
    }

    #[test]
    fn quotes_shell_and_applescript_safely() {
        assert_eq!(shell_quote("/tmp/a'b.plist"), "'/tmp/a'\"'\"'b.plist'");
        assert_eq!(
            applescript_escape("echo \"hi\" \\ test"),
            "echo \\\"hi\\\" \\\\ test"
        );
    }

    #[test]
    fn parses_launchctl_print_disabled_output() {
        let sample = r#"disabled services = {
            "com.example.foo" => disabled
            "com.example.bar" => enabled
        }"#;

        let parsed = parse_launchctl_disabled(sample);
        assert_eq!(parsed.get("com.example.foo"), Some(&true));
        assert_eq!(parsed.get("com.example.bar"), Some(&false));
    }
}
