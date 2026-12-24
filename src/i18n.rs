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
            Self::Zh => "已取消管理员授权，启动项状态未变更。",
            Self::En => "Administrator authorization canceled; item unchanged.",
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
