use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
mod macos;

/// The launch domain / location where a startup item is registered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StartupScope {
    UserAgent,
    GlobalAgent,
    GlobalDaemon,
}

impl StartupScope {
    pub fn requires_admin(self) -> bool {
        matches!(self, Self::GlobalAgent | Self::GlobalDaemon)
    }
}

/// Current runtime process status reported by launchd / process table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeStatus {
    Running { pid: u32 },
    Exited { code: i32 },
    Stopped,
    Unknown,
}

/// A single startup item discovered on the system.
#[derive(Debug, Clone)]
pub struct StartupItem {
    pub id: String,
    pub label: String,
    pub app_name: Option<String>,
    pub app_icon: Option<PathBuf>,
    pub executable: Option<String>,
    pub program: Option<String>,
    pub path: PathBuf,
    pub scope: StartupScope,
    pub enabled: bool,
    pub run_at_load: bool,
    pub target_missing: bool,
    pub runtime_status: RuntimeStatus,
}

/// Scans the current platform for startup items.
pub fn load_startup_items() -> Vec<StartupItem> {
    #[cfg(target_os = "macos")]
    {
        macos::scan_startup_items()
    }

    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

/// Enables or disables a startup item on the current platform.
pub fn set_startup_item_enabled(item: &StartupItem, enable: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::set_item_enabled(item, enable)
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (item, enable);
        Err("Toggling startup items is not implemented on this platform yet.".to_string())
    }
}

/// Stops and removes a leftover startup item configuration file.
pub fn remove_startup_item(item: &StartupItem) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::remove_item(item)
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = item;
        Err("Removing startup items is not implemented on this platform yet.".to_string())
    }
}

/// Opens Finder and selects the given file path.
pub fn reveal_in_finder(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::reveal_in_finder(path)
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Err("Revealing files is not implemented on this platform yet.".to_string())
    }
}

/// Reads a `.plist` file as human-readable XML text (converting binary plists when needed).
pub fn read_plist_preview(path: &Path) -> Result<String, String> {
    #[cfg(target_os = "macos")]
    {
        macos::read_plist_preview(path)
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Err("Plist preview is only supported on macOS.".to_string())
    }
}
