//! 清理引擎：日志、隔离区、恢复清单、计划框架、安全边界。
use crate::winapi;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const VERSION: &str = "2.8";

/// 全局日志收集器
pub struct Logger {
    pub lines: Vec<String>,
    pub log_dir: PathBuf,
    /// GUI 窗口句柄（WPARAM 形式），非 0 时通过 PostMessage 实时回传日志
    pub gui_hwnd: usize,
}

impl Logger {
    pub fn new() -> Self {
        Self { lines: Vec::new(), log_dir: log_dir(), gui_hwnd: 0 }
    }
    pub fn with_gui(hwnd: usize) -> Self {
        Self { lines: Vec::new(), log_dir: log_dir(), gui_hwnd: hwnd }
    }
    pub fn log(&mut self, level: &str, msg: &str) {
        let now = local_time();
        let line = format!("[{}] [{}] {}", now, level, msg);
        self.lines.push(line.clone());
        // GUI 模式已释放控制台，避免向无效句柄写入导致异常
        if self.gui_hwnd == 0 {
            println!("{}", line);
        }
        if self.gui_hwnd != 0 {
            unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;
                let boxed = Box::new(line);
                PostMessageW(self.gui_hwnd as *mut std::ffi::c_void, 0x0402, 0, Box::into_raw(boxed) as isize);
            }
        }
    }
    pub fn info(&mut self, msg: &str) { self.log("INFO", msg); }
    pub fn ok(&mut self, msg: &str) { self.log("OK", msg); }
    pub fn warn(&mut self, msg: &str) { self.log("WARN", msg); }
    pub fn err(&mut self, msg: &str) { self.log("ERR", msg); }
    pub fn step(&mut self, msg: &str) { self.log("STEP", msg); }

    pub fn save(&self) {
        let _ = fs::create_dir_all(&self.log_dir);
        let file = self.log_dir.join(format!("清理日志_{}.txt", timestamp()));
        let mut content = String::new();
        for line in &self.lines {
            content.push_str(line);
            content.push('\r');
            content.push('\n');
        }
        let _ = fs::write(&file, content.as_bytes());
    }
}

/// 日志目录：桌面 WinCleanLogs
pub fn log_dir() -> PathBuf {
    let desktop = desktop_path();
    desktop.join("WinCleanLogs")
}

fn desktop_path() -> PathBuf {
    // 用 KnownFolder API 更可靠，这里用 USERPROFILE\Desktop 兜底
    if let Ok(prof) = std::env::var("USERPROFILE") {
        let d = PathBuf::from(&prof).join("Desktop");
        if d.exists() { return d; }
    }
    PathBuf::from("C:\\Users\\Public\\Desktop")
}

pub fn timestamp() -> String {
    // 用系统时间格式化，避免 chrono 依赖
    let (y, mo, d, h, mi, s) = now_parts();
    format!("{:04}{:02}{:02}_{:02}{:02}{:02}", y, mo, d, h, mi, s)
}

fn local_time() -> String {
    let (_, _, _, h, mi, s) = now_parts();
    format!("{:02}:{:02}:{:02}", h, mi, s)
}

fn now_parts() -> (i32, u32, u32, u32, u32, u32) {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        (st.wYear as i32, st.wMonth as u32, st.wDay as u32,
         st.wHour as u32, st.wMinute as u32, st.wSecond as u32)
    }
}

/// 隔离区：将目录/文件移入隔离区，记录恢复清单
pub struct Quarantine {
    pub root: PathBuf,
    pub log_dir: PathBuf,
    pub restore_records: Vec<String>,
}

impl Quarantine {
    pub fn new() -> Self {
        let ld = log_dir();
        let root = ld.join(format!("Quarantine_{}", timestamp()));
        let _ = fs::create_dir_all(root.join("Dirs"));
        let _ = fs::create_dir_all(root.join("Files"));
        let _ = fs::create_dir_all(root.join("Shortcuts"));
        let _ = fs::create_dir_all(root.join("StartLayout"));
        Self { root, log_dir: ld, restore_records: Vec::new() }
    }

    /// 归档目录（移动到隔离区，可还原）
    pub fn archive_dir(&mut self, path: &Path, desc: &str, logger: &mut Logger) -> bool {
        if !path.exists() { return false; }
        if !is_safe_delete_path(path) {
            logger.warn(&format!("拒绝归档（受保护路径）：{}", path.display()));
            return false;
        }
        let name = safe_name(path);
        let dest = self.root.join("Dirs").join(&name);
        let dest = unique_path(dest);
        match fs::rename(path, &dest) {
            Ok(_) => {
                self.restore_records.push(format!(
                    "目录｜{}｜{}｜{}", desc, path.display(), dest.display()));
                true
            }
            Err(e) => {
                // 跨盘或占用时用 copy+delete
                match copy_dir_recursive(path, &dest) {
                    Ok(_) => {
                        let _ = fs::remove_dir_all(path);
                        self.restore_records.push(format!(
                            "目录｜{}｜{}｜{}", desc, path.display(), dest.display()));
                        true
                    }
                    Err(_) => {
                        logger.warn(&format!("归档失败（{}）：{}", e, path.display()));
                        false
                    }
                }
            }
        }
    }

    /// 归档文件
    pub fn archive_file(&mut self, path: &Path, desc: &str, logger: &mut Logger) -> bool {
        if !path.exists() { return false; }
        let name = safe_name(path);
        let dest = unique_path(self.root.join("Files").join(&name));
        match fs::rename(path, &dest) {
            Ok(_) => {
                self.restore_records.push(format!(
                    "文件｜{}｜{}｜{}", desc, path.display(), dest.display()));
                true
            }
            Err(e) => {
                logger.warn(&format!("归档文件失败（{}）：{}", e, path.display()));
                false
            }
        }
    }

    /// 直接删除（不可恢复，仅专项目用）
    pub fn direct_delete(&mut self, path: &Path, desc: &str, logger: &mut Logger) -> bool {
        if !path.exists() { return false; }
        if !is_safe_delete_path(path) {
            logger.warn(&format!("拒绝删除（受保护路径）：{}", path.display()));
            return false;
        }
        let result = if path.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        };
        match result {
            Ok(_) => {
                self.restore_records.push(format!(
                    "直接删除（不可恢复）｜{}｜{}｜—", desc, path.display()));
                true
            }
            Err(e) => {
                logger.warn(&format!("删除失败（{}）：{}", e, path.display()));
                false
            }
        }
    }

    /// 保存恢复清单
    pub fn save_manifest(&self, logger: &mut Logger) {
        let _ = fs::create_dir_all(&self.log_dir);
        let file = self.log_dir.join(format!("恢复清单_{}.txt", timestamp()));
        let mut content = String::new();
        content.push_str("Windows 清理工具 — 恢复清单\r\n");
        content.push_str(&format!("版本 v{}  时间 {}\r\n\r\n", VERSION, local_time()));
        content.push_str("说明：归档的目录/文件在隔离区，可拷回原位置。\r\n");
        content.push_str("格式：类型｜描述｜原位置｜隔离区位置\r\n\r\n");
        for r in &self.restore_records {
            content.push_str(r);
            content.push_str("\r\n");
        }
        content.push_str("\r\n还原方法：\r\n");
        content.push_str("  · 目录/文件：把隔离区里的备份拷回原位置。\r\n");
        content.push_str("  · 注册表：改前备份的 .reg 文件双击导入即可。\r\n");
        content.push_str("  · 启动项：把 Run 键里带 WCDisabled_ 前缀的值改回原名。\r\n");
        content.push_str("  · hosts：把备份的 hosts 拷回 C:\\Windows\\System32\\drivers\\etc\\hosts。\r\n");
        content.push_str("  · 空文件夹：New-Item -ItemType Directory -Path \"原位置\"。\r\n");
        let _ = fs::write(&file, content.as_bytes());
        logger.info(&format!("恢复清单已保存：{}", file.display()));
    }
}

/// 安全删除路径检查：保护系统根目录、用户主目录、程序目录
pub fn is_safe_delete_path(path: &Path) -> bool {
    let s = path.to_string_lossy().to_lowercase();
    let s = s.trim_end_matches('\\').to_string();
    if s.is_empty() { return false; }
    let protected = [
        "c:\\", "c:\\windows", "c:\\program files", "c:\\program files (x86)",
        "c:\\programdata", "c:\\users", "c:\\users\\public",
    ];
    for p in protected {
        if s == p { return false; }
    }
    // 用户主目录及其一级子目录
    if let Ok(prof) = std::env::var("USERPROFILE") {
        let p = prof.to_lowercase();
        if s == p.trim_end_matches('\\') { return false; }
        for sub in ["documents", "desktop", "downloads", "appdata", "pictures", "music", "videos"] {
            if s == format!("{}\\{}", p.trim_end_matches('\\'), sub) { return false; }
        }
    }
    // 保护名单：微软电脑管家等
    for name in ["Microsoft PC Manager", "微软电脑管家"] {
        if s.contains(&name.to_lowercase()) { return false; }
    }
    true
}

fn safe_name(path: &Path) -> String {
    let mut name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    name = name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_");
    if name.is_empty() { name = "unnamed".to_string(); }
    name
}

fn unique_path(mut p: PathBuf) -> PathBuf {
    if !p.exists() { return p; }
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let ext = p.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
    for i in 1..1000 {
        let n = if ext.is_empty() { format!("{}_{}", stem, i) } else { format!("{}_{}.{}", stem, i, ext) };
        let candidate = p.with_file_name(n);
        if !candidate.exists() { return candidate; }
    }
    p
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &target)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}
