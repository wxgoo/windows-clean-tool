//! 360 全家桶彻底清理（复活链拆除）。
//! 特征库与清理顺序整合自 Clean-360.ps1 / 360Cleaner.ps1，全部改为原生 Win32 实现：
//!   1. 结束非浏览器 360 进程（含改名组件，按路径与文件厂商签名识别）
//!   2. 禁用/删除计划任务、Run 自启守护（先断复活触发器）
//!   3. 停止并删除内核驱动服务、删除 System32\drivers 驱动文件（占用则登记重启删除）
//!   4. 删除注册表树、卸载项、App Paths、右键菜单/BHO/图标覆盖/挂钩/CLSID
//!   5. 删除防火墙规则、Defender 排除项与策略残留、安全中心注册
//!   6. 删除已知目录与广谱扫描命中的目录（takeown/icacls/rd 兜底）
//!   7. 修复浏览器劫持（FileExts UserChoice、IE 主页；默认浏览器提示手动改回）
//!   8. 所有注册表删除前导出 .reg 到隔离区
//! 边界：只保留 360 浏览器（安全浏览器 / 极速浏览器）；微软电脑管家与绿化版一律不动。
use crate::cleaner::{is_safe_delete_path, timestamp};
use crate::modules::Context;
use crate::opts::Opts;
use crate::winapi;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE,
};

const HKLM: HKEY = HKEY_LOCAL_MACHINE;
const HKCU: HKEY = HKEY_CURRENT_USER;

// ---------------- 特征库 ----------------

/// 精确进程名（不含 360se.exe / 360chrome.exe 等浏览器本体）
const SIG_PROCS: &[&str] = &[
    "360Tray.exe", "360Safe.exe", "360sd.exe", "360rp.exe", "360Rpt.exe",
    "360bdoctor.exe", "360Box.exe", "360DrvMgr.exe", "360Zip.exe", "360Pic.exe",
    "360huabao.exe", "360leakfixer.exe", "360doctor.exe", "360SafeSvc.exe",
    "sesvc.exe", "SeAppService.exe", "SeAppService64.exe", "QHSafeTray.exe",
    "zhudongfangyu.exe", "qdownloader.exe", "qdownloader32.exe", "SodaDownloader.exe",
    "seup.exe", "setup64.exe", "NetmProxy.exe", "NetmProxy64.exe", "safehp.exe",
    "cssdk.exe", "qcnethelpLancher.exe", "qcnethelpLancher64.exe",
    "xiaowucalendarscreen.exe", "xiaowucalendar.exe", "readertray.exe", "DsArk.exe",
];

/// 精确服务 / 驱动注册名
const SIG_SERVICES: &[&str] = &[
    "360elam64", "360AntiHacker", "360AntiHacker64", "360AvFlt", "360Box",
    "360FsFlt", "360Hvm", "360Hvm64", "360netmon", "360Camera", "360Sensor",
    "360SelfProtection", "360Base", "360Base64", "BAPIDRV", "BAPIDRV64",
    "QHActiveDefense", "QHNetFilter", "QHDrv", "zhudongfangyu", "360rp",
    "360Rpt", "360Safe", "360sd", "qmnetmon", "SysCleanProService",
    "LiveUpdate360", "360UpdateSrv",
];

/// System32\drivers 下的驱动文件
const SIG_DRIVERS: &[&str] = &[
    "360elam64.sys", "360Box.sys", "360AntiHacker.sys", "360AntiHacker64.sys",
    "360AvFlt.sys", "360FsFlt.sys", "360netmon.sys", "360Camera.sys",
    "360Base.sys", "360Base64.sys", "360Hvm.sys", "360Hvm64.sys",
    "BAPIDRV.sys", "BAPIDRV64.sys", "QHActiveDefense.sys", "QHNetFilter.sys",
    "360Sensor.sys", "360SelfProtection.sys", "qmnetmon.sys",
];

/// 用户级目录（相对 %APPDATA% / %LOCALAPPDATA%）
const USER_DIRS: &[(&str, &str)] = &[
    ("greencore", "360软件管家静默安装内核（复活链核心）"),
    ("GreenCore7z", "360预置安装包（chrome.7z）"),
    ("360huabao", "360画报弹窗推送组件"),
    ("360safe", "360安全卫士用户数据"),
    ("360Safe", "360安全卫士本地数据"),
    ("360sd", "360杀毒数据"),
    ("360Downloads", "360下载目录"),
    ("xiaowucalendar", "小吾万年历（360推广静默安装）"),
    ("qihoo", "奇虎通用数据"),
    ("Qihoo", "奇虎通用数据"),
    ("360Reader", "360AI办公 / 阅读器"),
    ("Reader", "360改名推广组件目录（仅按签名确认后删除）"),
];

/// 系统级目录
const SYSTEM_DIRS: &[(&str, &str)] = &[
    ("C:\\Program Files\\360", "360 程序目录"),
    ("C:\\Program Files (x86)\\360", "360 程序目录（32 位）"),
    ("C:\\ProgramData\\360safe", "360安全卫士数据"),
    ("C:\\ProgramData\\360SD", "360杀毒隔离区与缓存"),
    ("C:\\ProgramData\\Qihoo", "奇虎通用数据"),
    ("C:\\360Safe", "360安全卫士旧目录"),
    ("C:\\360Downloads", "360下载目录"),
];

/// 自启项名称（先断复活触发器）
const RUN_NAMES: &[&str] = &[
    "sesvc", "360huabao", "360Safe", "360Tray", "360sd", "360rp",
    "GreenCore", "xiaowucalendarscreen", "xiaowucalendar", "LiveUpdate360",
    "QHSafeTray", "360Box",
];

/// HKCU 注册表树（浏览器专属键 360se6 / 360Se / 360ChromeX 受保护）
const HKCU_TREES: &[&str] = &[
    "SOFTWARE\\360",
    "SOFTWARE\\360SoftMgr",
    "SOFTWARE\\360SoftWareMgr",
    "SOFTWARE\\360Safe",
    "SOFTWARE\\360DayPop",
    "SOFTWARE\\360Game5",
    "SOFTWARE\\360Newsld",
    "SOFTWARE\\LiveUpdate360",
    "SOFTWARE\\Qihoo",
    "SOFTWARE\\xiaowucalendar",
    "SOFTWARE\\xiaowucalendarscreen",
    "SOFTWARE\\Classes\\360Safe.ext.1",
    "SOFTWARE\\Classes\\360reader.pdf",
];

/// HKLM 注册表树
const HKLM_TREES: &[&str] = &[
    "SOFTWARE\\360Safe",
    "SOFTWARE\\WOW6432Node\\360Safe",
    "SOFTWARE\\360",
    "SOFTWARE\\WOW6432Node\\360",
    "SOFTWARE\\Qihoo",
    "SOFTWARE\\WOW6432Node\\Qihoo",
    "SOFTWARE\\LiveUpdate360",
    "SOFTWARE\\WOW6432Node\\LiveUpdate360",
    "SOFTWARE\\Classes\\360reader.pdf",
];

/// 360 文件关联 ProgID（卸载后形成死链，双击打不开文件）
const PROG_IDS: &[&str] = &[
    "360seURL", "360sePDF", "360SeTXT", "360SeSES", "360SeIMG", "360SeVIDEO",
    "360reader.pdf", "360Safe.ext.1",
];

const SHELL_EXT_ROOTS: &[&str] = &[
    "SOFTWARE\\Classes\\*\\shellex\\ContextMenuHandlers",
    "SOFTWARE\\Classes\\Directory\\shellex\\ContextMenuHandlers",
    "SOFTWARE\\Classes\\Directory\\Background\\shellex\\ContextMenuHandlers",
    "SOFTWARE\\Classes\\Directory\\shellex\\DragDropHandlers",
    "SOFTWARE\\Classes\\Folder\\shellex\\ContextMenuHandlers",
    "SOFTWARE\\Classes\\AllFilesystemObjects\\shellex\\ContextMenuHandlers",
    "SOFTWARE\\Classes\\Drive\\shellex\\ContextMenuHandlers",
    "SOFTWARE\\Classes\\*\\shellex\\PropertySheetHandlers",
    "SOFTWARE\\Classes\\Directory\\shellex\\PropertySheetHandlers",
];

const RUN_KEY_PATHS: &[&str] = &[
    "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
    "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
];

// ---------------- 判定 ----------------

/// 360 浏览器相关（保留不卸载）
fn is_browser_keep(s: &str) -> bool {
    let n = s.to_lowercase();
    if !n.contains("360") { return false; }
    n.contains("浏览器") || n.contains("browser") || n.contains("360se")
        || n.contains("360chrome") || n.contains("360chromex")
}

/// 是否命中 360 相关特征（浏览器受保护）
fn is_360_hit(s: &str) -> bool {
    let n = s.to_lowercase();
    if n.is_empty() || is_browser_keep(&n) { return false; }
    const TOKENS: &[&str] = &[
        "360", "qihoo", "qihu", "奇虎", "三六零",
        "greencore", "xiaowu", "huabao", "zhudongfangyu", "bapidrv",
        "qhactivedefense", "qhnetfilter", "qmnetmon", "liveupdate360",
        "sodadownloader", "qdownloader", "netmproxy", "qhsafetray",
        "360box", "seappservice", "cssdk", "qcnethelp", "syscleanpro",
        "readertray", "dsark",
    ];
    TOKENS.iter().any(|t| n.contains(t))
}

/// 显示名/产品名匹配：避免纯数字 360 误伤资源号（如 @FirewallAPI.dll,-36001）
fn is_360_brand(s: &str) -> bool {
    let n = s.to_lowercase();
    let t = n.trim_start();
    if t.is_empty() || is_browser_keep(t) { return false; }
    if t.starts_with("360") || t.starts_with("qihoo") || t.starts_with("qihu") || t.starts_with("奇虎") {
        return true;
    }
    const WORDS: &[&str] = &[
        "360安全", "360杀毒", "360压缩", "360驱动", "360软件", "360云盘",
        "360壁纸", "360桌面", "360画报", "360看图", "360清理", "360c盘",
        "360ai", "360文件", "360游戏", "360影视", "360手机", "360企业",
    ];
    WORDS.iter().any(|w| t.contains(w))
}

/// 从 PE 版本资源读取 CompanyName，用于识别改名伪装组件
fn file_company(path: &Path) -> Option<String> {
    let wide = winapi::path_to_wide(path);
    unsafe {
        let mut handle: u32 = 0;
        let size = GetFileVersionInfoSizeW(wide.as_ptr(), &mut handle);
        if size == 0 { return None; }
        let mut buf = vec![0u8; size as usize];
        if GetFileVersionInfoW(wide.as_ptr(), handle, size, buf.as_mut_ptr() as *mut c_void) == 0 {
            return None;
        }
        // 先取翻译表，再用实际语言代码页查 CompanyName
        let mut trans_ptr: *mut c_void = std::ptr::null_mut();
        let mut trans_len: u32 = 0;
        if VerQueryValueW(
            buf.as_ptr() as *const c_void,
            winapi::to_wide("\\VarFileInfo\\Translation").as_ptr(),
            &mut trans_ptr,
            &mut trans_len,
        ) == 0 || trans_len < 4
        {
            return None;
        }
        let lang = *(trans_ptr as *const u16);
        let codepage = *(trans_ptr.add(2) as *const u16);
        let query = format!("\\StringFileInfo\\{:04x}{:04x}\\CompanyName", lang, codepage);
        let mut val_ptr: *mut c_void = std::ptr::null_mut();
        let mut val_len: u32 = 0;
        if VerQueryValueW(
            buf.as_ptr() as *const c_void,
            winapi::to_wide(&query).as_ptr(),
            &mut val_ptr,
            &mut val_len,
        ) == 0 || val_ptr.is_null()
        {
            return None;
        }
        let slice = std::slice::from_raw_parts(val_ptr as *const u16, val_len as usize);
        Some(winapi::from_wide(slice))
    }
}

fn is_360_binary(path: &Path) -> bool {
    if is_360_hit(&path.to_string_lossy()) { return true; }
    match file_company(path) {
        Some(co) => is_360_hit(&co),
        None => false,
    }
}

// ---------------- 注册表辅助 ----------------

fn open_key(hive: HKEY, sub: &str, access: u32) -> Option<HKEY> {
    let mut out: HKEY = 0 as HKEY;
    let wide = winapi::to_wide(sub);
    let rc = unsafe { RegOpenKeyExW(hive, wide.as_ptr(), 0, access, &mut out) };
    if rc == ERROR_SUCCESS { Some(out) } else { None }
}

fn read_string(key: HKEY, name: &str) -> Option<String> {
    let wide = winapi::to_wide(name);
    let mut typ: u32 = 0;
    let mut len: u32 = 4096;
    let mut buf = vec![0u8; len as usize];
    let rc = unsafe {
        RegQueryValueExW(key, wide.as_ptr(), std::ptr::null(), &mut typ, buf.as_mut_ptr(), &mut len)
    };
    if rc != ERROR_SUCCESS || len == 0 { return None; }
    if typ == REG_SZ || typ == REG_EXPAND_SZ {
        let units = (len as usize / 2).min(buf.len() / 2);
        let u16s: Vec<u16> = buf[..units * 2]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        Some(winapi::from_wide(&u16s))
    } else {
        None
    }
}

fn enum_subkeys(key: HKEY) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..4096u32 {
        let mut buf = [0u16; 512];
        let mut size = buf.len() as u32;
        let rc = unsafe {
            RegEnumKeyExW(
                key, i, buf.as_mut_ptr(), &mut size, std::ptr::null(),
                std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(),
            )
        };
        if rc != ERROR_SUCCESS { break; }
        out.push(winapi::from_wide(&buf));
    }
    out
}

fn enum_values(key: HKEY) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for i in 0..2048u32 {
        let mut name = [0u16; 512];
        let mut name_len = name.len() as u32;
        let mut typ: u32 = 0;
        let mut data = vec![0u8; 4096];
        let mut data_len = data.len() as u32;
        let rc = unsafe {
            RegEnumValueW(
                key, i, name.as_mut_ptr(), &mut name_len, std::ptr::null(),
                &mut typ, data.as_mut_ptr(), &mut data_len,
            )
        };
        if rc != ERROR_SUCCESS { break; }
        let vname = winapi::from_wide(&name);
        if typ != REG_SZ && typ != REG_EXPAND_SZ { continue; }
        let units = (data_len as usize / 2).min(data.len() / 2);
        let u16s: Vec<u16> = data[..units * 2]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        out.push((vname, winapi::from_wide(&u16s)));
    }
    out
}

fn reg_path(hive_name: &str, sub: &str) -> String {
    format!("{}\\{}", hive_name, sub)
}

/// 删除前导出 .reg 备份到隔离区
fn backup_reg(ctx: &mut Context, full_key: &str, label: &str) {
    let dir = ctx.quarantine.root.join("Registry");
    let _ = fs::create_dir_all(&dir);
    let safe: String = label
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .collect();
    let dest = dir.join(format!("360_{}_{}.reg", safe, timestamp()));
    let dest_s = dest.to_string_lossy().to_string();
    let (code, _) = winapi::run_command("reg.exe", &["export", full_key, &dest_s, "/y"]);
    if code == 0 {
        ctx.quarantine
            .restore_records
            .push(format!("注册表｜360 {}｜{}｜{}", label, full_key, dest.display()));
    }
}

fn delete_reg_tree(ctx: &mut Context, hive_name: &str, hive: HKEY, sub: &str, label: &str) -> bool {
    let full = reg_path(hive_name, sub);
    if open_key(hive, sub, KEY_READ as u32).is_none() { return false; }
    if ctx.dry_run {
        ctx.log.info(&format!("[预览] 删除 360 注册表树：{}（{}）", full, label));
        return true;
    }
    backup_reg(ctx, &full, label);
    if let Some(k) = open_key(hive, sub, KEY_READ as u32 | KEY_WRITE as u32) {
        unsafe { RegDeleteTreeW(k, std::ptr::null()); }
        unsafe { RegCloseKey(k); }
    }
    if open_key(hive, sub, KEY_READ as u32).is_none() {
        ctx.log.ok(&format!("已删除 360 注册表树：{}", full));
        true
    } else {
        ctx.log.warn(&format!("删除注册表树失败（需管理员或权限受限）：{}", full));
        false
    }
}

fn delete_reg_value(
    ctx: &mut Context, hive_name: &str, hive: HKEY, sub: &str, name: &str, label: &str,
) -> bool {
    let Some(k) = open_key(hive, sub, KEY_READ as u32 | KEY_WRITE as u32) else { return false; };
    if ctx.dry_run {
        unsafe { RegCloseKey(k); }
        ctx.log.info(&format!("[预览] 删除 360 {}：{}\\{} = {}", label, hive_name, sub, name));
        return true;
    }
    let full = reg_path(hive_name, sub);
    backup_reg(ctx, &full, label);
    let wide = winapi::to_wide(name);
    let rc = unsafe { RegDeleteValueW(k, wide.as_ptr()) };
    unsafe { RegCloseKey(k); }
    if rc == ERROR_SUCCESS {
        ctx.log.info(&format!("已删除 360 {}：{} = {}", label, full, name));
        true
    } else {
        ctx.log.warn(&format!("删除 360 {} 失败：{} = {}", label, full, name));
        false
    }
}

// ---------------- 1. 进程 ----------------

fn running_360_processes() -> Vec<(u32, String, String)> {
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE { return out; }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let name = winapi::from_wide(&entry.szExeFile);
                let pid = entry.th32ProcessID;
                let mut path = String::new();
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if !h.is_null() {
                    let mut buf = [0u16; 1024];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0 {
                        path = winapi::from_wide(&buf);
                    }
                    // 关闭句柄时同时尝试结束进程，避免在循环里重复打开
                    if !is_browser_keep(&name) && !is_browser_keep(&path) {
                        let hit = SIG_PROCS.iter().any(|p| name.eq_ignore_ascii_case(p))
                            || is_360_hit(&name)
                            || (!path.is_empty() && is_360_binary(Path::new(&path)));
                        if hit {
                            let kill = OpenProcess(PROCESS_TERMINATE, 0, pid);
                            if !kill.is_null() {
                                TerminateProcess(kill, 1);
                                unsafe { CloseHandle(kill); }
                            }
                            out.push((pid, name, path));
                        }
                    }
                    CloseHandle(h);
                } else if !is_browser_keep(&name)
                    && (SIG_PROCS.iter().any(|p| name.eq_ignore_ascii_case(p)) || is_360_hit(&name))
                {
                    out.push((pid, name, String::new()));
                }
                if Process32NextW(snap, &mut entry) == 0 { break; }
            }
        }
        CloseHandle(snap);
    }
    out
}

fn stop_processes(ctx: &mut Context) {
    if ctx.dry_run {
        ctx.log.info("[预览] 结束 360 非浏览器进程与安全卫士守护进程（360se / 360chrome 保留）");
        return;
    }
    let list = running_360_processes();
    if list.is_empty() {
        ctx.log.info("未发现运行中的 360 非浏览器进程");
        return;
    }
    for (pid, name, path) in &list {
        if path.is_empty() {
            ctx.log.info(&format!("已结束 360 进程：{} (PID {})", name, pid));
        } else {
            ctx.log.info(&format!("已结束 360 进程：{} (PID {}) — {}", name, pid, path));
        }
    }
}

// ---------------- 2. 计划任务与自启 ----------------

fn clean_tasks(ctx: &mut Context) {
    let ps = "Get-ScheduledTask -ErrorAction SilentlyContinue | ForEach-Object { $a = ($_.Actions | ForEach-Object { \"$($_.Execute) $($_.Arguments)\" }) -join ' '; \"$($_.TaskPath)$($_.TaskName)`t$a\" }";
    let (_, out) = winapi::run_command("powershell.exe", &["-NoProfile", "-Command", ps]);
    let mut names: Vec<String> = Vec::new();
    for line in out.lines() {
        let t = line.trim();
        if t.is_empty() { continue; }
        let (task, cmd) = match t.split_once('\t') {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (t, ""),
        };
        if task.is_empty() { continue; }
        if !(is_360_hit(task) || is_360_hit(cmd)) { continue; }
        if !names.iter().any(|n| n == task) { names.push(task.to_string()); }
    }
    for name in names {
        if ctx.dry_run {
            ctx.log.info(&format!("[预览] 删除 360 计划任务：{}", name));
            continue;
        }
        let (code, _) = winapi::run_command("schtasks.exe", &["/delete", "/tn", &name, "/f"]);
        if code == 0 {
            ctx.log.ok(&format!("已删除 360 计划任务：{}", name));
        } else {
            ctx.log.warn(&format!("删除计划任务失败：{}", name));
        }
    }
}

fn clean_run_values(ctx: &mut Context) {
    for (hname, hive) in [("HKCU", HKCU), ("HKLM", HKLM), ("HKLM\\SOFTWARE\\WOW6432Node", HKLM)] {
        for sub in RUN_KEY_PATHS {
            let full_sub = if hname.starts_with("HKLM\\SOFTWARE\\WOW6432Node") {
                format!("SOFTWARE\\WOW6432Node\\{}", sub)
            } else {
                sub.to_string()
            };
            let Some(k) = open_key(hive, &full_sub, KEY_READ as u32) else { continue; };
            let vals = enum_values(k);
            unsafe { RegCloseKey(k); }
            for (vname, vdata) in vals {
                let hit = RUN_NAMES.iter().any(|n| vname.eq_ignore_ascii_case(n))
                    || is_360_brand(&vname)
                    || is_360_hit(&vdata);
                if !hit { continue; }
                delete_reg_value(ctx, hname, hive, &full_sub, &vname, "自启守护");
            }
        }
    }
    // 启动文件夹
    if let Ok(appdata) = std::env::var("APPDATA") {
        let startup = PathBuf::from(appdata)
            .join("Microsoft\\Windows\\Start Menu\\Programs\\Startup");
        clean_startup_folder(ctx, &startup);
    }
    if let Ok(progdata) = std::env::var("PROGRAMDATA") {
        let startup = PathBuf::from(progdata)
            .join("Microsoft\\Windows\\Start Menu\\Programs\\StartUp");
        clean_startup_folder(ctx, &startup);
    }
}

fn clean_startup_folder(ctx: &mut Context, dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return; };
    for e in entries.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if is_360_brand(&name) && !is_browser_keep(&name) && p.is_file() {
            if ctx.dry_run {
                ctx.log.info(&format!("[预览] 删除 360 启动文件夹项：{}", p.display()));
            } else if ctx.quarantine.archive_file(&p, "360启动项", ctx.log) {
                ctx.log.info(&format!("已归档 360 启动项：{}", p.display()));
            }
        }
    }
}

// ---------------- 3. 服务与驱动 ----------------

fn clean_services_and_drivers(ctx: &mut Context) {
    let Some(svc_root) = open_key(HKLM, "SYSTEM\\CurrentControlSet\\Services", KEY_READ as u32) else {
        return;
    };
    let names = enum_subkeys(svc_root);
    unsafe { RegCloseKey(svc_root); }

    let mut hit_names: Vec<String> = Vec::new();
    for name in &names {
        let Some(k) = open_key(HKLM, &format!("SYSTEM\\CurrentControlSet\\Services\\{}", name), KEY_READ as u32)
        else { continue; };
        let image = read_string(k, "ImagePath").unwrap_or_default();
        let display = read_string(k, "DisplayName").unwrap_or_default();
        unsafe { RegCloseKey(k); }

        let exact = SIG_SERVICES.iter().any(|s| name.eq_ignore_ascii_case(s));
        let by_img = !image.is_empty() && {
            let clean = image.trim_start_matches("\\??\\");
            let exe = if clean.starts_with('"') {
                clean.trim_start_matches('"').split('"').next().unwrap_or("")
            } else {
                clean.split_whitespace().next().unwrap_or("")
            };
            let exe_path = normalize_system_path(exe);
            is_360_hit(&clean) || (Path::new(&exe_path).exists() && is_360_binary(Path::new(&exe_path)))
        };
        if exact || by_img || is_360_brand(&display) {
            hit_names.push(name.clone());
        }
    }

    for name in &hit_names {
        if !winapi::is_admin() {
            ctx.log.warn(&format!("无管理员权限，跳过 360 服务/驱动：{}", name));
            continue;
        }
        if ctx.dry_run {
            ctx.log.info(&format!("[预览] 停止并删除 360 服务/驱动：{}", name));
            continue;
        }
        let _ = winapi::run_command("sc.exe", &["config", name.as_str(), "start=", "disabled"]);
        let _ = winapi::run_command("sc.exe", &["stop", name.as_str()]);
        let (code, _) = winapi::run_command("sc.exe", &["delete", name.as_str()]);
        if code == 0 {
            ctx.log.ok(&format!("已删除 360 服务/驱动：{}", name));
        } else {
            ctx.log.info(&format!("服务 {} 已标记删除（重启后生效）", name));
        }
    }

    // 删除 System32\drivers 下 360 内核驱动文件
    let drivers = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()))
        .join("System32\\drivers");
    if drivers.is_dir() {
        // 固定名单
        for f in SIG_DRIVERS {
            let p = drivers.join(f);
            if p.exists() { remove_driver_file(ctx, &p); }
        }
        // 广谱：目录内 360 / QH / BAPIDRV / ZhuDongFangYu 开头的 .sys
        if let Ok(entries) = fs::read_dir(&drivers) {
            for e in entries.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().to_string().to_lowercase();
                if !name.ends_with(".sys") { continue; }
                if name.starts_with("360") || name.starts_with("qh") || name.starts_with("bapidrv")
                    || name.starts_with("zhudongfangyu") || name.starts_with("qmnetmon")
                {
                    remove_driver_file(ctx, &p);
                }
            }
        }
    }
}

fn normalize_system_path(p: &str) -> String {
    let mut s = p.to_string();
    if let Some(rest) = s.strip_prefix("\\SystemRoot\\") {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        s = format!("{}\\{}", root.trim_end_matches('\\'), rest);
    } else if let Some(rest) = s.strip_prefix("System32\\") {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        s = format!("{}\\System32\\{}", root.trim_end_matches('\\'), rest);
    }
    s
}

fn remove_driver_file(ctx: &mut Context, p: &Path) {
    if ctx.dry_run {
        ctx.log.info(&format!("[预览] 删除 360 内核驱动：{}", p.display()));
        return;
    }
    let _ = winapi::run_command("attrib.exe", &["-r", "-s", "-h", &p.to_string_lossy()]);
    if fs::remove_file(p).is_ok() {
        ctx.log.ok(&format!("已删除 360 内核驱动：{}", p.display()));
        return;
    }
    // 被内核占用：登记 PendingFileRenameOperations，重启时由内核删除
    if add_pending_file_delete(p) {
        ctx.log.warn(&format!("驱动被占用，已登记重启后删除：{}", p.display()));
    } else {
        ctx.log.warn(&format!("删除内核驱动失败：{}", p.display()));
    }
}

fn add_pending_file_delete(path: &Path) -> bool {
    let Some(k) = open_key(
        HKLM,
        "SYSTEM\\CurrentControlSet\\Control\\Session Manager",
        KEY_READ as u32 | KEY_WRITE as u32,
    ) else { return false; };
    let mut data = vec![0u8; 65536];
    let mut typ: u32 = 0;
    let mut len = data.len() as u32;
    let existing = unsafe {
        RegQueryValueExW(
            k,
            winapi::to_wide("PendingFileRenameOperations").as_ptr(),
            std::ptr::null(),
            &mut typ,
            data.as_mut_ptr(),
            &mut len,
        )
    };
    let mut items: Vec<String> = Vec::new();
    if existing == ERROR_SUCCESS && typ == REG_MULTI_SZ {
        let units = len as usize / 2;
        let u16s: Vec<u16> = data[..units * 2]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let mut cur = String::new();
        for c in u16s {
            if c == 0 {
                if !cur.is_empty() { items.push(std::mem::take(&mut cur)); }
            } else {
                cur.push(char::from_u32(c as u32).unwrap_or('\u{fffd}'));
            }
        }
    }
    let entry = format!("\\??\\{}", path.display());
    if !items.contains(&entry) {
        items.push(entry);
        items.push(String::new());
    }
    let mut wide: Vec<u16> = Vec::new();
    for s in &items {
        wide.extend(winapi::to_wide(s).iter().take(winapi::to_wide(s).len() - 1));
    }
    wide.push(0);
    wide.push(0);
    let bytes: Vec<u8> = wide.iter().flat_map(|c| c.to_le_bytes()).collect();
    let rc = unsafe {
        RegSetValueExW(
            k,
            winapi::to_wide("PendingFileRenameOperations").as_ptr(),
            0,
            REG_MULTI_SZ,
            bytes.as_ptr(),
            bytes.len() as u32,
        )
    };
    unsafe { RegCloseKey(k); }
    rc == ERROR_SUCCESS
}

// ---------------- 4. 注册表树 / 卸载项 / App Paths / 壳扩展 ----------------

fn clean_reg_trees(ctx: &mut Context) {
    for sub in HKCU_TREES {
        delete_reg_tree(ctx, "HKCU", HKCU, sub, "HKCU残留");
    }
    for sub in HKLM_TREES {
        delete_reg_tree(ctx, "HKLM", HKLM, sub, "HKLM残留");
    }
    // 动态扫描：HKLM\SOFTWARE、WOW6432Node、HKCU\Software 下 360 / Qihoo / 奇虎 开头的一级子键
    for (hname, hive, root) in [
        ("HKLM", HKLM, "SOFTWARE"),
        ("HKLM\\SOFTWARE\\WOW6432Node", HKLM, "SOFTWARE\\WOW6432Node"),
        ("HKCU", HKCU, "Software"),
    ] {
        let Some(k) = open_key(hive, root, KEY_READ as u32) else { continue; };
        let subs = enum_subkeys(k);
        unsafe { RegCloseKey(k); }
        for name in subs {
            if !(is_360_brand(&name) || name.eq_ignore_ascii_case("LiveUpdate360")) { continue; }
            let full_sub = format!("{}\\{}", root, name);
            delete_reg_tree(ctx, hname, hive, &full_sub, "动态扫描");
        }
    }
    // App Paths
    for (hname, hive, root) in [
        ("HKLM", HKLM, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths"),
        ("HKCU", HKCU, "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths"),
    ] {
        let Some(k) = open_key(hive, root, KEY_READ as u32) else { continue; };
        let subs = enum_subkeys(k);
        unsafe { RegCloseKey(k); }
        for name in subs {
            if is_360_brand(&name) {
                delete_reg_tree(ctx, hname, hive, &format!("{}\\{}", root, name), "App Paths");
            }
        }
    }
    // ProgID 文件关联处理器
    for pid in PROG_IDS {
        for (hname, hive, root) in [
            ("HKCU", HKCU, "SOFTWARE\\Classes"),
            ("HKLM", HKLM, "SOFTWARE\\Classes"),
        ] {
            let sub = format!("{}\\{}", root, pid);
            if open_key(hive, &sub, KEY_READ as u32).is_some() {
                delete_reg_tree(ctx, hname, hive, &sub, "文件关联");
            }
        }
    }
}

fn clsid_server(guid: &str) -> String {
    for sub in [
        format!("SOFTWARE\\Classes\\CLSID\\{}\\InprocServer32", guid),
        format!("SOFTWARE\\Classes\\WOW6432Node\\CLSID\\{}\\InprocServer32", guid),
        format!("SOFTWARE\\Classes\\CLSID\\{}\\LocalServer32", guid),
        format!("SOFTWARE\\Classes\\WOW6432Node\\CLSID\\{}\\LocalServer32", guid),
    ] {
        if let Some(k) = open_key(HKLM, &sub, KEY_READ as u32) {
            let v = read_string(k, "").unwrap_or_default();
            unsafe { RegCloseKey(k); }
            if !v.is_empty() { return v.trim_matches('"').to_string(); }
        }
    }
    String::new()
}

fn clean_shell_extensions(ctx: &mut Context) {
    let mut roots: Vec<String> = SHELL_EXT_ROOTS.iter().map(|s| s.to_string()).collect();
    roots.push("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\ShellIconOverlayIdentifiers".into());
    roots.push("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Browser Helper Objects".into());

    for root in &roots {
        let Some(k) = open_key(HKLM, root, KEY_READ as u32) else { continue; };
        let subs = enum_subkeys(k);
        unsafe { RegCloseKey(k); }
        for name in &subs {
            let sub = format!("{}\\{}", root, name);
            let Some(ck) = open_key(HKLM, &sub, KEY_READ as u32) else { continue; };
            let default_val = read_string(ck, "").unwrap_or_default();
            unsafe { RegCloseKey(ck); }
            let guid = default_val.trim();
            let srv = if guid.starts_with('{') && guid.ends_with('}') {
                clsid_server(guid)
            } else {
                String::new()
            };
            if is_360_brand(name) || is_360_hit(&srv) {
                delete_reg_tree(ctx, "HKLM", HKLM, &sub, "壳扩展");
            }
        }
    }

    // ShellExecuteHooks 挂钩值
    for root in [
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\ShellExecuteHooks",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Explorer\\ShellExecuteHooks",
    ] {
        let Some(k) = open_key(HKLM, root, KEY_READ as u32) else { continue; };
        let vals = enum_values(k);
        unsafe { RegCloseKey(k); }
        for (name, _) in vals {
            let srv = clsid_server(&name);
            if is_360_hit(&srv) || is_360_brand(&name) {
                delete_reg_value(ctx, "HKLM", HKLM, root, &name, "挂钩值");
            }
        }
    }

    // Approved 已批准扩展项
    let approved = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Shell Extensions\\Approved";
    if let Some(k) = open_key(HKLM, approved, KEY_READ as u32) {
        let vals = enum_values(k);
        unsafe { RegCloseKey(k); }
        for (name, data) in vals {
            if is_360_brand(&data) || is_360_hit(&clsid_server(&name)) {
                delete_reg_value(ctx, "HKLM", HKLM, approved, &name, "已批准扩展");
            }
        }
    }
}

// ---------------- 5. 防火墙 / Defender / 安全中心 ----------------

fn clean_firewall_rules(ctx: &mut Context) {
    if !winapi::is_admin() { return; }
    let ps = "Get-NetFirewallRule -ErrorAction SilentlyContinue | ForEach-Object { \"$($_.Name)`t$($_.DisplayName)\" }";
    let (_, out) = winapi::run_command("powershell.exe", &["-NoProfile", "-Command", ps]);
    let mut hit = Vec::new();
    for line in out.lines() {
        let t = line.trim();
        if t.is_empty() { continue; }
        let (name, disp) = t.split_once('\t').unwrap_or((t, ""));
        if is_360_brand(disp) || name.to_lowercase().starts_with("360")
            || name.to_lowercase().starts_with("qihoo")
            || name.to_lowercase().starts_with("zhudongfangyu")
            || is_360_hit(name)
        {
            if !hit.contains(&name.to_string()) { hit.push(name.to_string()); }
        }
    }
    for name in hit {
        if ctx.dry_run {
            ctx.log.info(&format!("[预览] 删除 360 防火墙规则：{}", name));
            continue;
        }
        let (code, _) = winapi::run_command(
            "netsh.exe", &["advfirewall", "firewall", "delete", "rule", &format!("name={}", name)]
        );
        if code == 0 { ctx.log.ok(&format!("已删除 360 防火墙规则：{}", name)); }
    }
}

/// 仅在确认存在 360 痕迹时，才恢复被 360 接管的 Defender 禁用策略
fn has_360_presence() -> bool {
    for sub in ["SOFTWARE\\360Safe", "SOFTWARE\\360", "SOFTWARE\\Qihoo", "SOFTWARE\\WOW6432Node\\360Safe"] {
        if open_key(HKLM, sub, KEY_READ as u32).is_some() { return true; }
    }
    for sub in ["SOFTWARE\\360", "SOFTWARE\\360Safe", "SOFTWARE\\Qihoo"] {
        if open_key(HKCU, sub, KEY_READ as u32).is_some() { return true; }
    }
    let progdata = std::env::var("PROGRAMDATA").unwrap_or_default();
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    if !progdata.is_empty() && PathBuf::from(&progdata).join("360safe").exists() { return true; }
    if !local.is_empty() && (PathBuf::from(&local).join("greencore").exists()
        || PathBuf::from(&local).join("360Safe").exists())
    {
        return true;
    }
    let svc_root = "SYSTEM\\CurrentControlSet\\Services";
    if let Some(k) = open_key(HKLM, svc_root, KEY_READ as u32) {
        let names = enum_subkeys(k);
        unsafe { RegCloseKey(k); }
        if names.iter().any(|n| SIG_SERVICES.iter().any(|s| n.eq_ignore_ascii_case(s))) {
            return true;
        }
    }
    false
}

fn clean_defender_leftover(ctx: &mut Context) {
    // Defender 排除项中指向 360 路径的项
    for sub in [
        "SOFTWARE\\Microsoft\\Windows Defender\\Exclusions\\Paths",
        "SOFTWARE\\Microsoft\\Windows Defender\\Exclusions\\Processes",
        "SOFTWARE\\Policies\\Microsoft\\Windows Defender\\Exclusions\\Paths",
        "SOFTWARE\\Policies\\Microsoft\\Windows Defender\\Exclusions\\Processes",
    ] {
        let Some(k) = open_key(HKLM, sub, KEY_READ as u32) else { continue; };
        let vals = enum_values(k);
        unsafe { RegCloseKey(k); }
        for (name, _) in vals {
            if is_360_hit(&name) {
                delete_reg_value(ctx, "HKLM", HKLM, sub, &name, "Defender排除项");
            }
        }
    }
    // 360 接管时写下的 Defender 禁用策略（仅在确认存在 360 痕迹时恢复）
    if has_360_presence() {
        let pol = "SOFTWARE\\Policies\\Microsoft\\Windows Defender";
        if let Some(k) = open_key(HKLM, pol, KEY_READ as u32) {
            let vals = enum_values(k);
            unsafe { RegCloseKey(k); }
            for (name, data) in vals {
                if (name == "DisableAntiSpyware" || name == "DisableAntiVirus") && data != "0" {
                    delete_reg_value(ctx, "HKLM", HKLM, pol, &name, "Defender禁用策略");
                }
            }
        }
        let rt = "SOFTWARE\\Policies\\Microsoft\\Windows Defender\\Real-Time Protection";
        if let Some(k) = open_key(HKLM, rt, KEY_READ as u32) {
            let vals = enum_values(k);
            unsafe { RegCloseKey(k); }
            for (name, data) in vals {
                if name.starts_with("Disable") && data != "0" && data != "False" {
                    delete_reg_value(ctx, "HKLM", HKLM, rt, &name, "Defender实时保护策略");
                }
            }
        }
    }
    // 安全中心 Provider 注册（通常需 SeTakeOwnershipPrivilege）
    for root in [
        "SOFTWARE\\Microsoft\\Security Center\\Provider\\Av",
        "SOFTWARE\\Microsoft\\Security Center\\Provider\\Fw",
    ] {
        let Some(k) = open_key(HKLM, root, KEY_READ as u32) else { continue; };
        let subs = enum_subkeys(k);
        unsafe { RegCloseKey(k); }
        for name in &subs {
            let sub = format!("{}\\{}", root, name);
            if let Some(ck) = open_key(HKLM, &sub, KEY_READ as u32) {
                let disp = read_string(ck, "DISPLAYNAME").unwrap_or_default();
                unsafe { RegCloseKey(ck); }
                if is_360_brand(&disp) || is_360_brand(name) {
                    delete_reg_tree(ctx, "HKLM", HKLM, &sub, "安全中心注册");
                }
            }
        }
    }
}

// ---------------- 6. 目录清理（含强制删除兜底） ----------------

fn clean_dirs(ctx: &mut Context) {
    let appdata = PathBuf::from(std::env::var("APPDATA").unwrap_or_default());
    let local = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default());
    let prof = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default());
    let progdata = PathBuf::from(std::env::var("PROGRAMDATA").unwrap_or_default());
    let pf = PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into()));
    let pf86 = PathBuf::from(std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| "C:\\Program Files (x86)".into()));
    let systemroot = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()));

    let mut candidates: Vec<(PathBuf, &'static str)> = Vec::new();
    for (name, desc) in USER_DIRS {
        if !appdata.as_os_str().is_empty() { candidates.push((appdata.join(name), desc)); }
        if !local.as_os_str().is_empty() { candidates.push((local.join(name), desc)); }
    }
    for (p, desc) in SYSTEM_DIRS {
        candidates.push((PathBuf::from(p), desc));
    }
    if !prof.as_os_str().is_empty() {
        candidates.push((prof.join("360Downloads"), "360下载目录"));
    }
    // 从服务 ImagePath 反推 360 安装根目录
    let svc_root = "SYSTEM\\CurrentControlSet\\Services";
    if let Some(k) = open_key(HKLM, svc_root, KEY_READ as u32) {
        for name in enum_subkeys(k) {
            let sub = format!("{}\\{}", svc_root, name);
            let Some(sk) = open_key(HKLM, &sub, KEY_READ as u32) else { continue; };
            let image = read_string(sk, "ImagePath").unwrap_or_default();
            unsafe { RegCloseKey(sk); }
            if !is_360_hit(&image) { continue; }
            let clean = image.trim_start_matches("\\??\\");
            let exe = normalize_system_path(if clean.starts_with('"') {
                clean.trim_start_matches('"').split('"').next().unwrap_or("")
            } else {
                clean.split_whitespace().next().unwrap_or("")
            });
            let mut dir = PathBuf::from(&exe).parent().map(|p| p.to_path_buf());
            while let Some(d) = dir {
                let n = d.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if is_360_brand(&n) {
                    candidates.push((d.clone(), "从服务映像反推的 360 安装目录"));
                    break;
                }
                dir = d.parent().map(|p| p.to_path_buf());
            }
        }
        unsafe { RegCloseKey(k); }
    }

    // 广谱扫描常见根目录下 360 / Qihoo / 奇虎 开头的一级目录
    let roots = [
        pf.clone(), pf86.clone(), progdata.clone(), local.clone(),
        appdata.clone(), prof.clone(), systemroot.clone(),
    ];
    for root in roots {
        if !root.is_dir() { continue; }
        if let Ok(entries) = fs::read_dir(&root) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if is_360_brand(&name) && e.path().is_dir() {
                    candidates.push((e.path(), "广谱扫描命中的 360 目录"));
                }
            }
        }
    }

    // 去重 + 去父子重复（Windows 路径大小写不敏感）
    candidates.sort_by(|a, b| a.0.to_string_lossy().len().cmp(&b.0.to_string_lossy().len()));
    let mut final_list: Vec<(PathBuf, &'static str)> = Vec::new();
    for (p, desc) in candidates {
        if !p.exists() || !is_safe_delete_path(&p) || is_browser_keep(&p.to_string_lossy()) { continue; }
        let low = p.to_string_lossy().to_lowercase();
        let dup = final_list.iter().any(|(q, _)| {
            let qs = format!("{}\\", q.to_string_lossy().to_lowercase().trim_end_matches('\\'));
            low == qs.trim_end_matches('\\') || low.starts_with(&qs)
        });
        if !dup { final_list.push((p, desc)); }
    }

    for (p, desc) in final_list {
        // 签名保护：仅靠名字命中的「Reader」目录，若不是 360 签名则跳过
        if p.file_name().map(|n| n.eq_ignore_ascii_case("Reader")).unwrap_or(false) {
            let has_360_bin = fs::read_dir(&p).ok().map(|es| {
                es.flatten().any(|e| {
                    let ep = e.path();
                    ep.extension().map(|x| x.eq_ignore_ascii_case("exe")).unwrap_or(false)
                        && is_360_binary(&ep)
                })
            }).unwrap_or(false);
            if !has_360_bin { continue; }
        }
        ctx.log.info(&format!("发现 360 残留目录：{}（{}）", p.display(), desc));
        ctx.remove_dir(&p, desc);
        if p.exists() && !ctx.dry_run {
            force_remove_dir(ctx, &p, desc);
        }
    }
}

/// 360 常给目录加限制性 ACL，逐级提权并兜底 rd /s /q
fn force_remove_dir(ctx: &mut Context, p: &Path, desc: &str) {
    if !is_safe_delete_path(p) { return; }
    let s = p.to_string_lossy().to_string();
    let _ = winapi::run_command("takeown.exe", &["/f", &s, "/r", "/d", "y"]);
    let _ = winapi::run_command(
        "icacls.exe", &[&s, "/grant", "*S-1-5-32-544:(OI)(CI)F", "/t", "/c", "/q"]
    );
    let _ = winapi::run_command("attrib.exe", &["-r", "-s", "-h", &s, "/s", "/d"]);
    let quoted = format!("\"{}\"", s);
    let (_, _) = winapi::run_command("cmd.exe", &["/c", "rd", "/s", "/q", &quoted]);
    if !p.exists() {
        ctx.quarantine.restore_records.push(format!(
            "直接删除（不可恢复）｜360 {}｜{}｜—", desc, s
        ));
        ctx.log.ok(&format!("已强制删除 360 目录：{}", s));
    } else {
        ctx.log.warn(&format!("目录被占用，请关闭相关程序并重启后再跑一次：{}", s));
    }
}

// ---------------- 7. 浏览器劫持修复 ----------------

fn repair_hijack(ctx: &mut Context) {
    // FileExts\...\UserChoice 指向 360 ProgID 的死链
    let fe_root = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts";
    if let Some(k) = open_key(HKCU, fe_root, KEY_READ as u32) {
        let exts = enum_subkeys(k);
        unsafe { RegCloseKey(k); }
        for ext in exts {
            let sub = format!("{}\\{}\\UserChoice", fe_root, ext);
            if let Some(uk) = open_key(HKCU, &sub, KEY_READ as u32) {
                let progid = read_string(uk, "ProgId").unwrap_or_default();
                unsafe { RegCloseKey(uk); }
                if progid.to_lowercase().starts_with("360") {
                    delete_reg_tree(ctx, "HKCU", HKCU, &sub, "文件关联劫持");
                }
            }
        }
    }
    // IE 主页被劫持
    let ie = "Software\\Microsoft\\Internet Explorer\\Main";
    if let Some(k) = open_key(HKCU, ie, KEY_READ as u32) {
        let start = read_string(k, "Start Page").unwrap_or_default();
        unsafe { RegCloseKey(k); }
        let low = start.to_lowercase();
        if low.contains("360") || low.contains("hao.360") || low.contains("2345") {
            if ctx.dry_run {
                ctx.log.info(&format!("[预览] 还原 IE 主页：{} -> about:blank", start));
            } else {
                backup_reg(ctx, &format!("HKCU\\{}", ie), "IE主页");
                if let Some(wk) = open_key(HKCU, ie, KEY_WRITE as u32) {
                    let val = winapi::to_wide("about:blank");
                    let bytes: Vec<u8> = val.iter().flat_map(|c| c.to_le_bytes()).collect();
                    let rc = unsafe {
                        RegSetValueExW(
                            wk, winapi::to_wide("Start Page").as_ptr(), 0, REG_SZ,
                            bytes.as_ptr(), bytes.len() as u32,
                        )
                    };
                    unsafe { RegCloseKey(wk); }
                    if rc == ERROR_SUCCESS {
                        ctx.log.ok(&format!("已还原 IE 主页：{} -> about:blank", start));
                    }
                }
            }
        }
    }
    // 默认浏览器 UserChoice 受哈希保护，仅提示
    let ua = "Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations\\http\\UserChoice";
    if let Some(k) = open_key(HKCU, ua, KEY_READ as u32) {
        let progid = read_string(k, "ProgId").unwrap_or_default();
        unsafe { RegCloseKey(k); }
        if progid.to_lowercase().contains("360") {
            ctx.log.warn(&format!("默认浏览器仍被 {} 占用，请到「设置 > 应用 > 默认应用」手动改回", progid));
        }
    }
}

// ---------------- 入口 ----------------

pub fn run(ctx: &mut Context, opts: &Opts) {
    if opts.get("skip_junk") { return; }
    ctx.log.step("拆除 360 复活链（驱动/服务/静默安装内核/推广引擎/壳扩展/劫持修复，保留 360 浏览器）...");
    stop_processes(ctx);
    clean_tasks(ctx);
    clean_run_values(ctx);
    clean_services_and_drivers(ctx);
    clean_reg_trees(ctx);
    clean_shell_extensions(ctx);
    clean_firewall_rules(ctx);
    clean_defender_leftover(ctx);
    clean_dirs(ctx);
    repair_hijack(ctx);
}
