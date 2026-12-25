use std::{
    collections::HashMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use super::{StartupItem, StartupScope};

/// Scans standard user and system-wide macOS LaunchAgent / LaunchDaemon directories.
pub fn scan_startup_items() -> Vec<StartupItem> {
    let user_disabled = read_launchctl_disabled_user();
    let system_disabled = read_launchctl_disabled_domain("system");

    let mut items = Vec::new();

    if let Some(home) = std::env::var_os("HOME") {
        let user_agents = PathBuf::from(home).join("Library/LaunchAgents");
        scan_dir(&user_agents, StartupScope::UserAgent, &user_disabled, &mut items);
    }

    scan_dir(
        Path::new("/Library/LaunchAgents"),
        StartupScope::GlobalAgent,
        &user_disabled,
        &mut items,
    );
    scan_dir(
        Path::new("/Library/LaunchDaemons"),
        StartupScope::GlobalDaemon,
        &system_disabled,
        &mut items,
    );

    items.sort_by(|a, b| a.scope.cmp(&b.scope).then_with(|| a.label.cmp(&b.label)));
    items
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

fn scan_dir(
    dir: &Path,
    scope: StartupScope,
    disabled_overrides: &HashMap<String, bool>,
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
        if let Some(item) = parse_plist_file(&path, scope, disabled_overrides) {
            out.push(item);
        }
    }
}

fn parse_plist_file(
    path: &Path,
    scope: StartupScope,
    disabled_overrides: &HashMap<String, bool>,
) -> Option<StartupItem> {
    let value = plist::Value::from_file(path).ok()?;
    parse_plist_value(path, scope, &value, disabled_overrides)
}

fn parse_plist_value(
    path: &Path,
    scope: StartupScope,
    value: &plist::Value,
    disabled_overrides: &HashMap<String, bool>,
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
    let target_missing = check_target_missing(executable.as_deref(), std::env::var_os("HOME").as_deref());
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
        executable,
        program,
        path: path.to_path_buf(),
        scope,
        enabled: !is_disabled,
        run_at_load,
        target_missing,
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

fn check_target_missing(executable: Option<&str>, home: Option<&std::ffi::OsStr>) -> bool {
    let Some(raw) = executable.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };

    let resolved: PathBuf = if let Some(rest) = raw.strip_prefix("~/") {
        let Some(home_dir) = home else {
            return false;
        };
        PathBuf::from(home_dir).join(rest)
    } else if raw.starts_with('/') {
        PathBuf::from(raw)
    } else {
        // Non-absolute command names rely on PATH resolution; avoid false positives.
        return false;
    };

    // Only flag as missing when the OS confirms the path does not exist (ignore EACCES).
    matches!(resolved.try_exists(), Ok(false))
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
