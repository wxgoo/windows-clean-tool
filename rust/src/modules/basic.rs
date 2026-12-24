//! 基础清理：缓存、Windows 垃圾、回收站、聊天记录、注册表残留、残留目录、启动项、空文件夹
use crate::cleaner::{is_safe_delete_path, timestamp};
use crate::modules::Context;
use crate::opts::Opts;
use std::fs;
use std::path::{Path, PathBuf};

fn env(name: &str) -> PathBuf {
    PathBuf::from(std::env::var(name).unwrap_or_default())
}

fn local() -> PathBuf { env("LOCALAPPDATA") }
fn roaming() -> PathBuf { env("APPDATA") }
fn program_data() -> PathBuf { PathBuf::from("C:\\ProgramData") }

pub fn run(ctx: &mut Context, opts: &Opts) {
    if !opts.get("skip_cache") { clean_cache(ctx); }
    if !opts.get("skip_winjunk") { clean_win_junk(ctx); }
    if !opts.get("keep_bin") { empty_recycle_bin(ctx); }
    if !opts.get("skip_chat") { clean_chat(ctx, opts); }
    if !opts.get("skip_reg") { clean_registry(ctx); }
    if !opts.get("skip_residue") { clean_residue(ctx); }
    if !opts.get("skip_startup") { clean_startup(ctx, opts); }
    if !opts.get("skip_empty_dirs") { remove_empty_dirs(ctx); }
}

fn clean_cache(ctx: &mut Context) {
    ctx.log.step("清理缓存与临时文件...");
    let mut paths: Vec<PathBuf> = Vec::new();
    let l = local();
    // 浏览器与系统临时
    paths.push(l.join("Temp"));
    paths.push(env("TEMP"));
    paths.push(PathBuf::from("C:\\Windows\\Temp"));
    paths.push(l.join("Microsoft\\Windows\\INetCache"));
    paths.push(l.join("Microsoft\\Windows\\WebCache"));
    paths.push(roaming().join("Microsoft\\Windows\\Recent"));
    // 开发工具缓存
    paths.push(l.join("pip\\Cache"));
    paths.push(l.join("npm-cache"));
    paths.push(l.join("Yarn\\Cache"));
    paths.push(roaming().join("npm\\cache"));
    paths.push(l.join("Google\\Chrome\\User Data\\Default\\Cache"));
    paths.push(l.join("Microsoft\\Edge\\User Data\\Default\\Cache"));
    for p in paths {
        if p.exists() && is_safe_delete_path(&p) {
            ctx.clear_dir_contents(&p, "缓存");
        }
    }
}

fn clean_win_junk(ctx: &mut Context) {
    ctx.log.step("清理 Windows 系统垃圾...");
    let w = PathBuf::from("C:\\Windows");
    let mut paths = vec![
        w.join("SoftwareDistribution\\Download"),
        w.join("SoftwareDistribution\\DataStore\\Logs"),
        w.join("WinSxS\\Temp"),
        w.join("Minidump"),
        roaming().join("Microsoft\\Windows\\WER\\ReportArchive"),
        roaming().join("Microsoft\\Windows\\WER\\ReportQueue"),
        local().join("Microsoft\\Windows\\WER\\Temp"),
        program_data().join("Microsoft\\Windows\\WER"),
        local().join("Microsoft\\Windows\\DeliveryOptimization"),
        w.join("System32\\spool\\PRINTERS"),
        env("TEMP"),
    ];
    // 错误报告
    paths.push(roaming().join("Microsoft\\Windows\\WER"));
    for p in paths {
        if p.exists() && is_safe_delete_path(&p) {
            ctx.clear_dir_contents(&p, "Windows 垃圾");
        }
    }
    // Windows.old（可选）
    if ctx.opts.get("win_old") {
        let old = PathBuf::from("C:\\Windows.old");
        if old.exists() {
            ctx.log.warn("删除 Windows.old（之后无法回退旧系统）");
            ctx.remove_dir(&old, "Windows.old");
        }
    }
}

fn empty_recycle_bin(ctx: &mut Context) {
    ctx.log.step("清空回收站...");
    // 用 Shell.Application 的 NameSpace(10).EmptyRecycleBin 不便，直接删除 $R 文件
    for drive in ["C:", "D:", "E:", "F:"] {
        let rb = PathBuf::from(format!("{}\\$RECYCLE.BIN", drive));
        if rb.exists() && is_safe_delete_path(&rb) {
            ctx.clear_dir_contents(&rb, "回收站");
        }
    }
}

fn clean_chat(ctx: &mut Context, opts: &Opts) {
    ctx.log.step("清理聊天记录缓存...");
    let l = local();
    let r = roaming();
    let targets = [
        (r.join("Tencent\\WeChat\\WeChat Files"), "微信"),
        (l.join("Tencent\\WeChat\\WeChat Files"), "微信"),
        (r.join("Tencent\\QQ"), "QQ"),
        (l.join("Tencent\\QQ"), "QQ"),
        (r.join("Tencent\\TIM"), "TIM"),
        (r.join("Tencent\\WeCom"), "企业微信"),
    ];
    for (base, name) in targets {
        if !base.exists() { continue; }
        // 只删 Cache/FileStorage 等缓存子目录，保留账号配置
        for sub in ["Cache", "cache", "FileStorage\\Cache", "Temp", "temp"] {
            let p = base.join(sub);
            if p.exists() && is_safe_delete_path(&p) {
                ctx.clear_dir_contents(&p, &format!("{}缓存", name));
            }
        }
        if !opts.get("keep_chat") {
            // 完整模式：删除数据目录（保留配置）—— 这里谨慎处理，只清缓存
            ctx.log.info(&format!("{}：仅清缓存，登录配置与账号信息保留", name));
        }
    }
}

fn clean_registry(ctx: &mut Context) {
    ctx.log.step("检查注册表失效卸载项...");
    // 注册表清理需要 winreg 或直接 Win32 Reg API；这里用 reg.exe 导出备份后处理
    // 为保持零依赖，先用 reg query 列出失效项，记录到日志（不自动删除，避免误伤）
    let paths = [
        "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "HKCU\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ];
    let mut n = 0;
    for key in paths {
        let (code, out) = crate::winapi::run_command("reg.exe", &["query", key, "/s", "/f", "InstallLocation"]);
        if code == 0 {
            // 检查 InstallLocation 指向的路径是否还存在
            for line in out.lines() {
                if line.contains("REG_SZ") && line.contains(":") {
                    if let Some(pos) = line.find("REG_SZ") {
                        let val = line[pos + 6..].trim().trim_matches('"');
                        if val.len() > 3 && val.contains(':') && !Path::new(val).exists() {
                            n += 1;
                            ctx.log.info(&format!("失效注册表项：{} → {}", key, val));
                        }
                    }
                }
            }
        }
    }
    if n == 0 { ctx.log.info("未发现明显失效的注册表卸载项"); }
    else { ctx.log.info(&format!("发现 {} 个失效项（请人工确认后再删，避免误伤）", n)); }
}

fn clean_residue(ctx: &mut Context) {
    ctx.log.step("检查已卸载软件残留目录...");
    let mut roots = vec![
        PathBuf::from("C:\\Program Files"),
        PathBuf::from("C:\\Program Files (x86)"),
        program_data().join("Microsoft\\Windows\\Start Menu\\Programs"),
        roaming().join("Microsoft\\Windows\\Start Menu\\Programs"),
    ];
    roots.push(roaming());
    let keywords = ["360", "腾讯管家", "电脑管家", "2345", "毒霸", "金山", "baidu", "库库", "GenFlow"];
    for root in roots {
        if !root.exists() { continue; }
        if let Ok(entries) = fs::read_dir(&root) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                // 保护 360 浏览器及 360 安装父目录（浏览器可能装在其下）
                if name.contains("360") && (
                    name == "360" || name.contains("浏览器") || name.contains("browser")
                        || name.contains("360se") || name.contains("360chrome")
                ) { continue; }
                if keywords.iter().any(|k| name.contains(&k.to_lowercase())) {
                    let p = e.path();
                    if p.is_dir() {
                        ctx.log.info(&format!("残留目录候选：{}", p.display()));
                        ctx.remove_dir(&p, "已卸载软件残留");
                    }
                }
            }
        }
    }
}

fn clean_startup(ctx: &mut Context, opts: &Opts) {
    ctx.log.step("检查开机启动项...");
    // 启动文件夹
    let startup_dirs = [
        roaming().join("Microsoft\\Windows\\Start Menu\\Programs\\Startup"),
        program_data().join("Microsoft\\Windows\\Start Menu\\Programs\\Startup"),
    ];
    let ai_keywords = [
        "chatgpt", "deepseek", "yuanbao", "元宝", "doubao", "豆包", "kimi",
        "通义", "文心", "智谱", "讯飞", "manus", "trae", "cursor", "codegeex",
    ];
    for dir in startup_dirs {
        if !dir.exists() { continue; }
        if let Ok(entries) = fs::read_dir(&dir) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                let is_ai = ai_keywords.iter().any(|k| name.contains(k));
                let is_all = opts.get("startup_all");
                if is_ai || is_all {
                    // 保护微软电脑管家
                    if name.contains("pc manager") || name.contains("微软电脑管家") { continue; }
                    ctx.log.info(&format!("禁用启动项：{}", e.path().display()));
                    ctx.remove_dir(&e.path(), "AI/推广启动项");
                }
            }
        }
    }
    // 注册表 Run 项：通过 reg.exe 重命名（可还原）— 这里只列出
    let (_, out) = crate::winapi::run_command("reg.exe", &[
        "query", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
    ]);
    if out.contains("REG_SZ") {
        ctx.log.info("检测到注册表 Run 启动项（详见日志）");
    }
}

fn remove_empty_dirs(ctx: &mut Context) {
    ctx.log.step("移除空文件夹...");
    let roots = [
        program_data().join("Microsoft\\Windows\\Start Menu\\Programs"),
        roaming().join("Microsoft\\Windows\\Start Menu\\Programs"),
        PathBuf::from("C:\\Users\\Public\\Desktop"),
    ];
    let protect = ["Startup", "Administrative Tools", "System Tools", "Windows Tools"];
    let mut n = 0;
    for root in roots {
        if !root.exists() { continue; }
        n += remove_empty_recursive(&root, &root, &protect, ctx);
    }
    ctx.log.info(&format!("已移除 {} 个空文件夹（空目录可重建）", n));
}

fn remove_empty_recursive(dir: &Path, root: &Path, protect: &[&str], ctx: &mut Context) -> usize {
    if !dir.is_dir() || dir == root { return 0; }
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    if protect.iter().any(|p| name.eq_ignore_ascii_case(p)) { return 0; }
    let mut n = 0;
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.path().is_dir() {
                n += remove_empty_recursive(&e.path(), root, protect, ctx);
            }
        }
    }
    // 删除自身（若已空）
    if let Ok(entries) = fs::read_dir(dir) {
        if entries.count() == 0 {
            if !ctx.dry_run && fs::remove_dir(dir).is_ok() {
                n += 1;
                ctx.log.info(&format!("移除空文件夹：{}", dir.display()));
            }
        }
    }
    n
}
