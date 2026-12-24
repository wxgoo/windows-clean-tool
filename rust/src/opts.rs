//! 选项定义与命令行参数解析。
//! 与 PowerShell 版 switch 一一对应，界面顺序即此处顺序。
use std::collections::HashMap;

/// (key, ps1 参数, 界面文字, 默认)
pub const OPTION_SPEC: &[(&str, &str, &str, bool)] = &[
    ("skip_chat", "-SkipChat", "不动聊天记录（微信 / QQ / TIM / 企业微信）", false),
    ("keep_chat", "-KeepChatConfig", "聊天记录只删数据，保留登录配置和账号信息", false),
    ("skip_junk", "-SkipJunk", "不卸载流氓软件（360 系只保留浏览器 / Win工具箱 / 万能画报 等）", false),
    ("interactive", "-InteractiveUninstall", "卸载时逐个弹出软件自己的卸载界面（默认静默卸载）", false),
    ("skip_360", "-Skip360", "不动 360 浏览器设置（默认关后台常驻/通知等）", false),
    ("skip_cache", "-SkipCache", "不清缓存和临时文件", false),
    ("keep_bin", "-KeepRecycleBin", "保留回收站（默认清空）", false),
    ("win_old", "-RemoveWindowsOld", "连 Windows.old 一起删（默认不动）", false),
    ("skip_appx", "-SkipAppx", "不卸载预装应用（Xbox/邮件日历/OneNote/OneDrive/Teams/国内不可用组件）", false),
    ("skip_shortcut", "-SkipShortcut", "不清理系统预装快捷方式（移入隔离区可还原）", false),
    ("component", "-ComponentCleanup", "深度清理系统组件存储（DISM；需管理员，耗时较长）", false),
    ("dev_repo", "-CleanDevRepos", "清理 Maven / NuGet 本地包仓库（开发机慎用，默认不动）", false),
    ("skip_reg", "-SkipReg", "不清理注册表失效残留（改前备份 .reg）", false),
    ("skip_residue", "-SkipResidue", "不清理已卸载软件残留目录（默认归档到隔离区）", false),
    ("skip_startup", "-SkipStartup", "不改开机启动项（默认把 AI 与推广软件自启改为不启动，可还原）", false),
    ("startup_all", "-StartupScope All", "启动项范围：勾=所有第三方自启（微软电脑管家除外）；不勾=仅 AI", false),
    ("clean_scripts", "-CleanOldScripts", "归档用户目录下老旧脚本（默认只读列出）", false),
    ("skip_siteblock", "-SkipSiteBlock", "不拦截网站（默认写 hosts 屏蔽游戏/博彩/广告/色情站，可还原）", false),
    ("site_game", "-SiteScope Game", "网站拦截范围：勾=仅游戏类；不勾=全部类别", false),
    ("skip_winjunk", "-SkipWinJunk", "不清 Windows 系统垃圾（更新日志/错误报告/转储/传递优化等）", false),
    ("skip_empty_dirs", "-SkipEmptyDirs", "保留空文件夹（默认把清理后留下的空目录一并移除）", false),
    ("keep_onedrive", "-KeepOneDrive", "保留 Microsoft OneDrive（v2.7 起默认卸载；同步文件夹始终归档可还原）", false),
    ("skip_pinned_tile", "-SkipPinnedTile", "保留开始菜单固定磁贴（默认取消固定，程序本体保留）", false),
    ("clean_wps_temp", "-CleanWpsPdfTemp", "清理 WPS PDF 临时文件（通常数 GB）", false),
    ("clean_genflow", "-CleanGenFlow", "清理百度库库AI 数据（GenFlowPro，可还原）", false),
    ("clean_rust_bak", "-CleanRustBak", "清理 Rust 旧备份（.cargo_bak / .rustup_bak，可还原）", false),
    ("clean_wb_bak", "-CleanWorkBuddyBak", "清理 WorkBuddy 迁移旧备份（可还原）", false),
    ("clean_dot_wb", "-CleanDotWorkbuddy", "清理 WorkBuddy 旧版迁移标记（不碰当前配置/会话）", false),
    ("clean_wb_dirs", "-CleanOldWorkBuddyDirs", "归档 WorkBuddy 旧快照目录（跳过当前工作区与近 2 天活跃目录）", false),
    ("clean_quark", "-CleanQuarkCache", "清理夸克网盘缓存（可再生）", false),
    ("clean_baidu", "-CleanBaiduCache", "清理百度网盘缓存（保留 module，可再生）", false),
    ("clean_model_cache", "-CleanModelCaches", "清理模型缓存（~/.cache 下 huggingface/modelscope/paddle）", false),
    ("clean_dev_cache", "-CleanDevCaches", "清理开发工具缓存（Gradle/Rust/PaddleX/Android/SSH）", false),
    ("clean_tool_logs", "-CleanToolLogs", "清理工具日志与临时文件（Trae/bsk/sheetagent/tmeet 等）", false),
    ("direct_delete", "-DirectDelete", "【深度】专项目录直接删除、不归档（立即释放空间；用户数据不受影响）", false),
];

#[derive(Clone)]
pub struct Opts {
    pub values: HashMap<String, bool>,
}

impl Opts {
    pub fn new() -> Self {
        let mut values = HashMap::new();
        for (key, _, _, default) in OPTION_SPEC {
            values.insert((*key).to_string(), *default);
        }
        Self { values }
    }

    pub fn get(&self, key: &str) -> bool {
        *self.values.get(key).unwrap_or(&false)
    }

    pub fn set(&mut self, key: &str, value: bool) {
        if self.values.contains_key(key) {
            self.values.insert(key.to_string(), value);
        }
    }

    /// 生成等效命令行参数列表（供内部执行与展示）
    pub fn to_args(&self) -> Vec<String> {
        let mut args = Vec::new();
        for (key, ps1, _, _) in OPTION_SPEC {
            if self.get(key) {
                // 带值参数（如 "-StartupScope All"）需要拆开
                for part in ps1.split_whitespace() {
                    args.push(part.to_string());
                }
            }
        }
        args
    }

    /// 从命令行参数解析（支持 -SkipChat 这类开关，忽略未知参数）
    pub fn from_args(args: &[String]) -> Self {
        let mut opts = Self::new();
        for arg in args {
            for (key, ps1, _, _) in OPTION_SPEC {
                let first = ps1.split_whitespace().next().unwrap_or("");
                if arg.eq_ignore_ascii_case(first) {
                    opts.set(key, true);
                    break;
                }
            }
        }
        opts
    }

    /// 一键预设
    pub fn apply_preset(&mut self, preset: usize) {
        match preset {
            0 => { // 温和：只清缓存垃圾
                for &(key, _, _, _) in OPTION_SPEC {
                    let skip = matches!(key,
                        "skip_chat"|"skip_junk"|"skip_360"|"skip_appx"|"skip_shortcut"|
                        "skip_reg"|"skip_residue"|"skip_startup"|"skip_siteblock"|
                        "skip_winjunk"|"skip_empty_dirs"|"skip_pinned_tile");
                    self.set(key, skip);
                }
                self.set("keep_onedrive", true);
            }
            1 => { // 标准：全部默认
                *self = Self::new();
            }
            2 => { // 深度：标准 + 全部专项 + 直接删除
                *self = Self::new();
                for &(key, _, _, _) in OPTION_SPEC {
                    if key.starts_with("clean_") && key != "clean_scripts" {
                        self.set(key, true);
                    }
                }
                self.set("win_old", true);
                self.set("component", true);
                self.set("direct_delete", true);
            }
            _ => { // 全不选：恢复为全 false 的默认状态
                *self = Self::new();
            }
        }
    }
}
