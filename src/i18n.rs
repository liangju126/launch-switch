use crate::startup::StartupScope;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Zh,
    En,
}

impl Language {
    pub fn app_title(self) -> &'static str {
        match self {
            Self::Zh => "LaunchSwitch",
            Self::En => "LaunchSwitch",
        }
    }

    pub fn refresh(self) -> &'static str {
        match self {
            Self::Zh => "刷新",
            Self::En => "Refresh",
        }
    }

    pub fn settings(self) -> &'static str {
        match self {
            Self::Zh => "设置",
            Self::En => "Settings",
        }
    }

    pub fn search_placeholder(self) -> &'static str {
        match self {
            Self::Zh => "搜索名称、命令或配置文件路径...",
            Self::En => "Search by label, program, or path...",
        }
    }

    pub fn filter_all(self) -> &'static str {
        match self {
            Self::Zh => "全部",
            Self::En => "All",
        }
    }

    pub fn scope_label(self, scope: StartupScope) -> &'static str {
        match (self, scope) {
            (Self::Zh, StartupScope::UserAgent) => "用户代理",
            (Self::Zh, StartupScope::GlobalAgent) => "全局代理",
            (Self::Zh, StartupScope::GlobalDaemon) => "系统守护进程",
            (Self::En, StartupScope::UserAgent) => "User Agent",
            (Self::En, StartupScope::GlobalAgent) => "Global Agent",
            (Self::En, StartupScope::GlobalDaemon) => "Global Daemon",
        }
    }

    pub fn scope_filter_label(self, scope: StartupScope) -> &'static str {
        match (self, scope) {
            (Self::Zh, StartupScope::UserAgent) => "用户代理",
            (Self::Zh, StartupScope::GlobalAgent) => "全局代理",
            (Self::Zh, StartupScope::GlobalDaemon) => "系统守护进程",
            (Self::En, StartupScope::UserAgent) => "User Agents",
            (Self::En, StartupScope::GlobalAgent) => "Global Agents",
            (Self::En, StartupScope::GlobalDaemon) => "Daemons",
        }
    }

    pub fn scope_description(self, scope: StartupScope) -> &'static str {
        match (self, scope) {
            (Self::Zh, StartupScope::UserAgent) => {
                "~/Library/LaunchAgents：仅在当前用户登录会话启动"
            }
            (Self::Zh, StartupScope::GlobalAgent) => {
                "/Library/LaunchAgents：对所有用户登录会话生效"
            }
            (Self::Zh, StartupScope::GlobalDaemon) => {
                "/Library/LaunchDaemons：系统开机即在后台运行，不依赖登录"
            }
            (Self::En, StartupScope::UserAgent) => {
                "~/Library/LaunchAgents: Starts for the current user session"
            }
            (Self::En, StartupScope::GlobalAgent) => {
                "/Library/LaunchAgents: Starts for all user login sessions"
            }
            (Self::En, StartupScope::GlobalDaemon) => {
                "/Library/LaunchDaemons: Runs at boot in the background as system"
            }
        }
    }

    pub fn run_at_load(self) -> &'static str {
        match self {
            Self::Zh => "加载即启动",
            Self::En => "RunAtLoad",
        }
    }

    pub fn enabled(self) -> &'static str {
        match self {
            Self::Zh => "已启用",
            Self::En => "Enabled",
        }
    }

    pub fn disabled(self) -> &'static str {
        match self {
            Self::Zh => "已禁用",
            Self::En => "Disabled",
        }
    }

    pub fn admin_required(self) -> &'static str {
        match self {
            Self::Zh => "需管理员",
            Self::En => "Admin",
        }
    }

    pub fn toggling(self) -> &'static str {
        match self {
            Self::Zh => "处理中...",
            Self::En => "Updating...",
        }
    }

    pub fn switch_tooltip(self, requires_admin: bool) -> &'static str {
        match (self, requires_admin) {
            (Self::Zh, true) => "切换启用状态（需要管理员授权）",
            (Self::Zh, false) => "切换启用状态",
            (Self::En, true) => "Toggle startup item (requires admin authorization)",
            (Self::En, false) => "Toggle startup item",
        }
    }

    pub fn version_label(self) -> &'static str {
        match self {
            Self::Zh => "版本",
            Self::En => "Version",
        }
    }

    pub fn toggle_failed_prefix(self) -> &'static str {
        match self {
            Self::Zh => "操作失败",
            Self::En => "Action failed",
        }
    }

    pub fn auth_canceled(self) -> &'static str {
        match self {
            Self::Zh => "已取消管理员授权，启动项未变更。",
            Self::En => "Administrator authorization canceled; item unchanged.",
        }
    }

    pub fn filter_leftovers(self, count: usize) -> String {
        match self {
            Self::Zh => format!("疑似残留 ({count})"),
            Self::En => format!("Leftovers ({count})"),
        }
    }

    pub fn target_missing_badge(self) -> &'static str {
        match self {
            Self::Zh => "目标缺失 · 疑似残留",
            Self::En => "Target Missing · Leftover",
        }
    }

    pub fn clean(self) -> &'static str {
        match self {
            Self::Zh => "清理",
            Self::En => "Clean",
        }
    }

    pub fn clean_tooltip(self, requires_admin: bool) -> &'static str {
        match (self, requires_admin) {
            (Self::Zh, true) => "停止并删除该系统级残留配置（需管理员授权）",
            (Self::Zh, false) => "停止并将该残留配置移至废纸篓",
            (Self::En, true) => "Stop and remove this system leftover plist (requires admin)",
            (Self::En, false) => "Stop and move this leftover plist to Trash",
        }
    }

    pub fn clean_confirm_title(self) -> &'static str {
        match self {
            Self::Zh => "确认清理疑似卸载残留？",
            Self::En => "Clean Leftover Startup Item?",
        }
    }

    pub fn clean_confirm_desc(
        self,
        label: &str,
        executable: Option<&str>,
        plist_path: &str,
        requires_admin: bool,
    ) -> String {
        let exe_text = executable.unwrap_or("-");
        match (self, requires_admin) {
            (Self::Zh, false) => format!(
                "启动项：{label}\n缺失的目标程序：{exe_text}\n配置文件：{plist_path}\n\n将先停止该服务并把配置文件移至废纸篓（可在废纸篓中恢复）。"
            ),
            (Self::Zh, true) => format!(
                "启动项：{label}\n缺失的目标程序：{exe_text}\n配置文件：{plist_path}\n\n将请求管理员授权以停用服务并删除该系统级配置文件。"
            ),
            (Self::En, false) => format!(
                "Label: {label}\nMissing target: {exe_text}\nConfig file: {plist_path}\n\nThis will unload the service and move the .plist file to Trash."
            ),
            (Self::En, true) => format!(
                "Label: {label}\nMissing target: {exe_text}\nConfig file: {plist_path}\n\nThis requires administrator authorization to disable the service and delete the .plist file."
            ),
        }
    }

    pub fn confirm_clean(self) -> &'static str {
        match self {
            Self::Zh => "确认清理",
            Self::En => "Remove",
        }
    }

    pub fn cancel(self) -> &'static str {
        match self {
            Self::Zh => "取消",
            Self::En => "Cancel",
        }
    }

    pub fn scanning(self) -> &'static str {
        match self {
            Self::Zh => "正在扫描启动项...",
            Self::En => "Scanning startup items...",
        }
    }

    pub fn running_pid(self, pid: u32) -> String {
        match self {
            Self::Zh => format!("运行中 · PID {pid}"),
            Self::En => format!("Running · PID {pid}"),
        }
    }

    pub fn exited_code(self, code: i32) -> String {
        match self {
            Self::Zh => format!("异常退出 ({code})"),
            Self::En => format!("Exited ({code})"),
        }
    }

    pub fn stopped(self) -> &'static str {
        match self {
            Self::Zh => "未运行",
            Self::En => "Stopped",
        }
    }

    pub fn reveal(self) -> &'static str {
        match self {
            Self::Zh => "定位",
            Self::En => "Finder",
        }
    }

    pub fn reveal_plist_tooltip(self) -> &'static str {
        match self {
            Self::Zh => "在 Finder 中显示 .plist 配置文件",
            Self::En => "Reveal .plist file in Finder",
        }
    }

    pub fn inspect(self) -> &'static str {
        match self {
            Self::Zh => "详情",
            Self::En => "Inspect",
        }
    }

    pub fn inspect_title(self) -> &'static str {
        match self {
            Self::Zh => "启动项详情",
            Self::En => "Startup Item Details",
        }
    }

    pub fn reveal_plist(self) -> &'static str {
        match self {
            Self::Zh => "在 Finder 中显示配置",
            Self::En => "Reveal .plist",
        }
    }

    pub fn reveal_program(self) -> &'static str {
        match self {
            Self::Zh => "在 Finder 中显示程序",
            Self::En => "Reveal Program",
        }
    }

    pub fn copy_label(self) -> &'static str {
        match self {
            Self::Zh => "复制 Label",
            Self::En => "Copy Label",
        }
    }

    pub fn plist_content(self) -> &'static str {
        match self {
            Self::Zh => ".plist 配置内容",
            Self::En => ".plist Content",
        }
    }

    pub fn command_label(self) -> &'static str {
        match self {
            Self::Zh => "执行命令",
            Self::En => "Command",
        }
    }

    pub fn plist_path_label(self) -> &'static str {
        match self {
            Self::Zh => "配置文件路径",
            Self::En => "Config File",
        }
    }

    pub fn empty_state(self) -> &'static str {
        match self {
            Self::Zh => "未找到匹配的启动项。",
            Self::En => "No matching startup items found.",
        }
    }

    pub fn settings_title(self) -> &'static str {
        match self {
            Self::Zh => "设置",
            Self::En => "Settings",
        }
    }

    pub fn language_section_title(self) -> &'static str {
        match self {
            Self::Zh => "界面语言",
            Self::En => "Language",
        }
    }

    pub fn language_section_desc(self) -> &'static str {
        match self {
            Self::Zh => "切换界面显示的中文或英文文案",
            Self::En => "Switch interface text between Chinese and English",
        }
    }

    pub fn theme_section_title(self) -> &'static str {
        match self {
            Self::Zh => "外观主题",
            Self::En => "Appearance",
        }
    }

    pub fn theme_section_desc(self) -> &'static str {
        match self {
            Self::Zh => "切换浅色或深色主题",
            Self::En => "Switch between Light and Dark theme",
        }
    }

    pub fn theme_light(self) -> &'static str {
        match self {
            Self::Zh => "浅色",
            Self::En => "Light",
        }
    }

    pub fn theme_dark(self) -> &'static str {
        match self {
            Self::Zh => "深色",
            Self::En => "Dark",
        }
    }

    pub fn scope_legend_title(self) -> &'static str {
        match self {
            Self::Zh => "启动项类型说明",
            Self::En => "Startup Scope Guide",
        }
    }

    pub fn done(self) -> &'static str {
        match self {
            Self::Zh => "完成",
            Self::En => "Done",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_all_startup_scopes_in_zh_and_en() {
        assert_eq!(Language::Zh.scope_label(StartupScope::UserAgent), "用户代理");
        assert_eq!(
            Language::Zh.scope_label(StartupScope::GlobalAgent),
            "全局代理"
        );
        assert_eq!(
            Language::Zh.scope_label(StartupScope::GlobalDaemon),
            "系统守护进程"
        );
        assert_eq!(
            Language::En.scope_label(StartupScope::UserAgent),
            "User Agent"
        );
    }
}
