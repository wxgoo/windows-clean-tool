//! 流氓/捆绑软件清理：
//! - 360 系：只保留 360 浏览器（安全浏览器 / 极速浏览器），其余全部清理；
//! - Win工具箱全家桶（%LOCALAPPDATA%\WINTOOLBOX）：压缩大师 / 万能画报 / Zero / Kantu / 360看图 等；
//! - 万能画报（huabao_wn）、360C盘扩容大师（360 Partition Master）等独立残留目录。
use crate::cleaner::timestamp;
use crate::modules::Context;
use crate::opts::Opts;
use crate::winapi;
use std::fs;
use std::path::{Path, PathBuf};

fn env_path(name: &str) -> PathBuf {
    PathBuf::from(std::env::var(name).unwrap_or_default())
}
fn local() -> PathBuf { env_path("LOCALAPPDATA") }
fn roaming() -> PathBuf { env_path("APPDATA") }
fn user_profile() -> PathBuf { env_path("USERPROFILE") }

/// 需要先结束的流氓软件进程（360 浏览器相关 360se.exe / 360chrome.exe 不在此列）
const JUNK_PROCS: &[&str] = &[
    "WinToolBox.exe", "winToolBoxSrv.exe", "WinInterceptSer.exe", "winIntercept.exe",
    "CClear.exe", "CClearSvr.exe", "PdfReader.exe", "pdfReaderSrv.exe",
    "ZipMaster.exe", "kUpdateSrv2.exe",
    "360Tray.exe", "360Safe.exe", "360sd.exe", "360rp.exe", "360DrvMgr.exe",
    "360Zip.exe", "360Pic.exe",
];

/// Win工具箱家族注册的后台服务（不先删服务会锁住目录删不掉）
const JUNK_SERVICES: &[&str] = &[
    "WinToolBoxUpdateSrv", "CClearUpdateSrv", "pdfReaderUpdateSrv",
    "KaoZipUpdateSrv", "WinInterceptUpdateSrv",
];

/// 流氓/捆绑软件名称关键词（小写比较）
const JUNK_KEYWORDS: &[&str] = &[
    // Win工具箱全家桶
    "万能画报", "huabao_wn",
    "wintoolbox", "win工具箱", "minisoft toolbox",
    "压缩大师", "zipmaster", "kaozip",
    "360c盘扩容大师", "360 partition master", "c盘扩容大师",
    "360看图", "360壁纸", "360桌面助手", "360清理大师", "360安全云盘",
    "360ai办公", "桌面助手",
    // 360 系（非浏览器）
    "360软件管家", "360驱动大师", "360压缩", "360安全卫士", "360杀毒", "360系统急救箱",
    // 其他国产流氓/捆绑
    "腾讯电脑管家", "qq电脑管家", "qq管家", "金山毒霸", "金山卫士",
    "百度卫士", "百度杀毒", "2345", "鲁大师", "驱动精灵", "驱动人生", "驱动总裁",
    "好压", "快压", "解压专家", "压缩宝", "极速压缩", "闪电压缩", "速压",
    "超级解压", "压缩管家", "win解压", "看图王", "小鸟壁纸", "桌面日历", "装机大师",
];

/// 保护名单：正规工具、绿化/便携版一律不动
const KEEP_KEYWORDS: &[&str] = &[
    "winrar", "7-zip", "bandizip", "peazip", "zarchiver",
    "microsoft pc manager", "微软电脑管家", "pc manager",
    "绿化", "绿色版", "便携", "免安装", "单文件版", "portable", "green",
];

fn is_360_browser(n: &str) -> bool {
    if !n.contains("360") { return false; }
    n.contains("浏览器") || n.contains("browser") || n.contains("360se") || n.contains("360chrome")
}

/// 名称是否命中流氓/捆绑软件（360 系仅浏览器受保护）
pub fn is_junk_name(name: &str) -> bool {
    let n = name.to_lowercase();
    if n.is_empty() { return false; }
    if KEEP_KEYWORDS.iter().any(|k| n.contains(k)) { return false; }
    // 360 系：除浏览器外一律清理
    if n.contains("360") { return !is_360_browser(&n); }
    JUNK_KEYWORDS.iter().any(|k| n.contains(k))
}

pub fn run(ctx: &mut Context, opts: &Opts) {
    if opts.get("skip_junk") { return; }
    ctx.log.step("清理流氓软件（360 系只保留浏览器 / Win工具箱 / 万能画报 / 压缩大师 等）...");
    stop_processes(ctx);
    remove_services(ctx);
    clean_known_dirs(ctx);
    clean_uninstall_entries(ctx);
    clean_run_values(ctx);
    clean_shortcuts(ctx);
}

fn stop_processes(ctx: &mut Context) {
    if ctx.dry_run {
        ctx.log.info("[预览] 结束流氓软件进程（WinToolBox / winInterceptSer / CClear / PdfReader / ZipMaster / 360 系等）");
        return;
    }
    let mut n = 0;
    for p in JUNK_PROCS {
        let (code, _) = winapi::run_command("taskkill.exe", &["/F", "/IM", p]);
        if code == 0 { n += 1; }
    }
    // 兜底：结束位于 Win工具箱 / 万能画报 / 360C盘扩容大师 等目录里的进程
    let ps = "Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -match 'winToolBox|WINTOOLBOX|huabao_wn|360 Partition Master|kantu' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }";
    let _ = winapi::run_command("powershell.exe", &["-NoProfile", "-Command", ps]);
    if n > 0 { ctx.log.info(&format!("已结束 {} 个流氓软件进程", n)); }
}

fn remove_services(ctx: &mut Context) {
    // 固定名单 + 按映像路径扫描到的服务
    let mut names: Vec<String> = JUNK_SERVICES.iter().map(|s| s.to_string()).collect();
    let ps = "Get-CimInstance Win32_Service | Where-Object { $_.PathName -match 'winToolBox|WINTOOLBOX|huabao_wn|360 Partition Master' } | ForEach-Object { $_.Name }";
    let (_, out) = winapi::run_command("powershell.exe", &["-NoProfile", "-Command", ps]);
    for line in out.lines() {
        let t = line.trim();
        if t.is_empty() { continue; }
        if !names.iter().any(|n| n.eq_ignore_ascii_case(t)) { names.push(t.to_string()); }
    }
    for name in &names {
        let (code, _) = winapi::run_command("sc.exe", &["query", name.as_str()]);
        if code != 0 { continue; }
        if ctx.dry_run {
            ctx.log.info(&format!("[预览] 停止并删除流氓软件服务：{}", name));
            continue;
        }
        if !winapi::is_admin() {
            ctx.log.warn(&format!("无管理员权限，跳过服务 {}（请「以管理员身份重启」后再清理）", name));
            continue;
        }
        let _ = winapi::run_command("sc.exe", &["stop", name.as_str()]);
        let (code, _) = winapi::run_command("sc.exe", &["delete", name.as_str()]);
        if code == 0 {
            ctx.log.ok(&format!("已删除流氓软件服务：{}", name));
        } else {
            ctx.log.warn(&format!("删除服务 {} 失败（退出码 {}）", name, code));
        }
    }
}

fn clean_known_dirs(ctx: &mut Context) {
    let l = local();
    let r = roaming();
    let candidates: Vec<(PathBuf, &'static str)> = vec![
        (l.join("winToolBox"), "Win工具箱全家桶（压缩大师/万能画报/Zero/Kantu 等）"),
        (r.join("huabao_wn"), "万能画报"),
        (l.join("huabao_wn"), "万能画报"),
        (r.join("360 Partition Master"), "360C盘扩容大师"),
        (l.join("360 Partition Master"), "360C盘扩容大师"),
        (r.join("360看图"), "360看图"),
        (l.join("360看图"), "360看图"),
        (r.join("360Pic"), "360看图"),
        (l.join("360Pic"), "360看图"),
        (r.join("kantu"), "Kantu 看图"),
        (l.join("kantu"), "Kantu 看图"),
        (l.join("Programs\\kantu"), "Kantu 看图"),
    ];
    for (p, desc) in candidates {
        if p.exists() {
            ctx.log.info(&format!("发现流氓软件目录：{}", p.display()));
            ctx.remove_dir(&p, desc);
        }
    }
}

#[derive(Default)]
struct RegEntry {
    key: String,
    display: String,
    install: String,
}

/// 解析 `reg query` 的 "名称  REG_XXX  数据" 行
fn split_reg_line(line: &str) -> Option<(String, String)> {
    let s = line.trim();
    let mut p = s.splitn(2, |c: char| c.is_whitespace());
    let name = p.next()?;
    let rest = p.next()?.trim_start();
    let mut p2 = rest.splitn(2, |c: char| c.is_whitespace());
    let _typ = p2.next()?;
    let data = p2.next().unwrap_or("").trim().to_string();
    Some((name.to_string(), data))
}

/// 取 reg query 行里类型（REG_SZ / REG_EXPAND_SZ / REG_DWORD）之后的数据部分
fn reg_value(s: &str) -> String {
    match s.find("REG_") {
        Some(pos) => {
            let after = &s[pos..];
            match after.find(|c: char| c.is_whitespace()) {
                Some(i) => after[i..].trim().to_string(),
                None => String::new(),
            }
        }
        None => s.trim().to_string(),
    }
}

fn backup_reg(ctx: &mut Context, key: &str, label: &str) {
    let dir = ctx.quarantine.root.join("Registry");
    let _ = fs::create_dir_all(&dir);
    let safe: String = label
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .collect();
    let dest = dir.join(format!("{}_{}.reg", safe, timestamp()));
    let dest_s = dest.to_string_lossy().to_string();
    let (code, _) = winapi::run_command("reg.exe", &["export", key, &dest_s, "/y"]);
    if code == 0 {
        ctx.quarantine
            .restore_records
            .push(format!("注册表｜{}｜{}｜{}", label, key, dest.display()));
    }
}

fn clean_uninstall_entries(ctx: &mut Context) {
    let roots = [
        "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "HKCU\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ];
    for root in roots {
        let (code, out) = winapi::run_command("reg.exe", &["query", root, "/s"]);
        if code != 0 { continue; }
        let mut cur = RegEntry::default();
        let mut entries: Vec<RegEntry> = Vec::new();
        for line in out.lines() {
            if line.starts_with("HKEY_") {
                if !cur.key.is_empty() && !cur.display.is_empty() { entries.push(cur); }
                cur = RegEntry { key: line.trim().to_string(), ..Default::default() };
                continue;
            }
            let t = line.trim();
            if t.is_empty() { continue; }
            if let Some(rest) = t.strip_prefix("DisplayName") {
                cur.display = reg_value(rest);
            } else if let Some(rest) = t.strip_prefix("InstallLocation") {
                cur.install = reg_value(rest);
            }
        }
        if !cur.key.is_empty() && !cur.display.is_empty() { entries.push(cur); }

        for e in entries {
            if !is_junk_name(&e.display) { continue; }
            if ctx.dry_run {
                ctx.log.info(&format!("[预览] 卸载流氓软件：{}（{}）", e.display, e.key));
                continue;
            }
            ctx.log.info(&format!("卸载流氓软件：{}", e.display));
            backup_reg(ctx, &e.key, &e.display);
            let (code, _) = winapi::run_command("reg.exe", &["delete", e.key.as_str(), "/f"]);
            if code == 0 {
                ctx.log.ok(&format!("已删除卸载项：{}", e.display));
            } else {
                ctx.log.warn(&format!("删除卸载项失败：{}（可能需要管理员权限）", e.display));
            }
            if !e.install.is_empty() {
                let p = PathBuf::from(e.install.trim().trim_matches('"').trim_end_matches('\\'));
                if p.exists() {
                    ctx.remove_dir(&p, &format!("{} 安装目录", e.display));
                }
            }
        }
    }
}

fn clean_run_values(ctx: &mut Context) {
    let keys = [
        "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
        "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run",
        "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
        "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
    ];
    for key in keys {
        let (code, out) = winapi::run_command("reg.exe", &["query", key]);
        if code != 0 { continue; }
        let mut backed = false;
        for line in out.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with("HKEY_") { continue; }
            let Some((vname, vdata)) = split_reg_line(t) else { continue; };
            if vdata.is_empty() { continue; }
            if !(is_junk_name(&vname) || is_junk_name(&vdata)) { continue; }
            if ctx.dry_run {
                ctx.log.info(&format!("[预览] 删除流氓软件启动项：{} = {}", vname, vdata));
                continue;
            }
            if !backed {
                backup_reg(ctx, key, "Run");
                backed = true;
            }
            let (code, _) = winapi::run_command("reg.exe", &["delete", key, "/v", vname.as_str(), "/f"]);
            if code == 0 {
                ctx.log.info(&format!("已删除流氓软件启动项：{}", vname));
            }
        }
    }
}

fn clean_shortcuts(ctx: &mut Context) {
    let roots = [
        user_profile().join("Desktop"),
        PathBuf::from("C:\\Users\\Public\\Desktop"),
        roaming().join("Microsoft\\Windows\\Start Menu\\Programs"),
        PathBuf::from("C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs"),
    ];
    for root in roots {
        scan_dir(ctx, &root, 0);
    }
}

/// 快捷方式目标（.lnk 内的路径字符串）是否指向受保护目录（如 HaoZip_Green 绿化版）
fn lnk_target_protected(path: &Path) -> bool {
    let Ok(bytes) = fs::read(path) else { return false; };
    let raw = String::from_utf8_lossy(&bytes).to_lowercase();
    let u16s: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let wide = String::from_utf16_lossy(&u16s).to_lowercase();
    let gbk = winapi::decode_output(&bytes).to_lowercase();
    let text = format!("{}|{}|{}", raw, wide, gbk);
    KEEP_KEYWORDS.iter().any(|k| text.contains(k))
}

fn scan_dir(ctx: &mut Context, dir: &Path, depth: u32) {
    if depth > 4 || !dir.is_dir() { return; }
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if is_junk_name(&name) {
                    ctx.log.info(&format!("移除流氓软件菜单目录：{}", p.display()));
                    ctx.remove_dir(&p, "流氓软件菜单目录");
                } else {
                    scan_dir(ctx, &p, depth + 1);
                }
            } else if name.to_lowercase().ends_with(".lnk") && is_junk_name(&name) {
                if lnk_target_protected(&p) { continue; }
                if ctx.dry_run {
                    ctx.log.info(&format!("[预览] 归档流氓软件快捷方式：{}", p.display()));
                } else if ctx.quarantine.archive_file(&p, "流氓软件快捷方式", ctx.log) {
                    ctx.log.info(&format!("已归档快捷方式：{}", p.display()));
                }
            }
        }
    }
}
