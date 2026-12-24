use std::path::PathBuf;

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

/// A single startup item discovered on the system.
#[derive(Debug, Clone)]
pub struct StartupItem {
    pub id: String,
    pub label: String,
    pub program: Option<String>,
    pub path: PathBuf,
    pub scope: StartupScope,
    pub enabled: bool,
    pub run_at_load: bool,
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
