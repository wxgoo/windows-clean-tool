#![windows_subsystem = "windows"]

// Windows 清理工具 — Rust 原生版 v2.8
// 单一 exe，无脚本依赖，无第三方运行时。
mod about;
mod cleaner;
mod gui;
mod help;
mod modules;
mod opts;
mod winapi;

use cleaner::{Logger, Quarantine};
use opts::Opts;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // 自检：验证 GBK 解码（DISM 中文乱码根治能力）
    if args.iter().any(|a| a == "-SelfTest") {
        ensure_console();
        self_test();
        return;
    }

    // 有命令行参数 → CLI 模式（便于无人值守与老的等效命令行）
    if !args.is_empty() {
        ensure_console();
        run_cli(&args);
        return;
    }

    // 无参数 → GUI 模式。
    // 链接为 windows 子系统，Windows 根本不会创建控制台，彻底杜绝黑窗口闪烁。
    gui::run_gui();
}

/// CLI / 自检模式专用：附加到父控制台，或新建一个控制台。
/// GUI 模式不会调用此函数，因此启动时完全不产生控制台窗口。
fn ensure_console() {
    unsafe {
        use windows_sys::Win32::Foundation::{
            GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
        };
        use windows_sys::Win32::Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        };
        use windows_sys::Win32::System::Console::{
            AllocConsole, AttachConsole, GetStdHandle, SetStdHandle, ATTACH_PARENT_PROCESS,
            STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
        };

        fn invalid(h: HANDLE) -> bool { h.is_null() || h == INVALID_HANDLE_VALUE }

        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            let _ = AllocConsole();
        }

        // 仅当标准句柄无效时才指向 CONIN$/CONOUT$；
        // 若 stdout 已被重定向到管道/文件，必须保留原句柄，否则输出会丢失。
        let out_name: Vec<u16> = "CONOUT$".encode_utf16().chain(std::iter::once(0)).collect();
        let in_name: Vec<u16> = "CONIN$".encode_utf16().chain(std::iter::once(0)).collect();
        let access = GENERIC_READ | GENERIC_WRITE;
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
        let out = GetStdHandle(STD_OUTPUT_HANDLE);
        let err = GetStdHandle(STD_ERROR_HANDLE);
        let input = GetStdHandle(STD_INPUT_HANDLE);

        if invalid(out) || invalid(err) {
            let conout: HANDLE = CreateFileW(
                out_name.as_ptr(), access, share, std::ptr::null_mut(),
                OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, std::ptr::null_mut(),
            );
            if invalid(out) { SetStdHandle(STD_OUTPUT_HANDLE, conout); }
            if invalid(err) { SetStdHandle(STD_ERROR_HANDLE, conout); }
        }
        if invalid(input) {
            let conin: HANDLE = CreateFileW(
                in_name.as_ptr(), access, share, std::ptr::null_mut(),
                OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, std::ptr::null_mut(),
            );
            SetStdHandle(STD_INPUT_HANDLE, conin);
        }
    }
}

fn run_cli(args: &[String]) {
    let opts = Opts::from_args(args);
    let execute = !args.iter().any(|a| a.eq_ignore_ascii_case("-Report") || a.eq_ignore_ascii_case("-Preview"));
    let mut log = Logger::new();
    log.step(&format!(
        "Windows 清理工具 v2.8 — {}（Rust 原生版）",
        if execute { "真实执行" } else { "扫描预览" }
    ));
    if !winapi::is_admin() {
        log.warn("当前非管理员，部分功能（DISM/卸载应用/hosts）将跳过");
    }

    let mut quarantine = Quarantine::new();
    {
        let mut ctx = modules::Context {
            opts: &opts,
            log: &mut log,
            quarantine: &mut quarantine,
            dry_run: !execute,
        };
        modules::run_all(&mut ctx, &opts);
    }
    if execute { quarantine.save_manifest(&mut log); }
    log.ok("执行完成");
    log.save();
}

/// 自检：验证外部命令中文输出解码正确（GBK/UTF-8 双路径）
fn self_test() {
    println!("=== Rust 清理工具自检 ===");
    println!("管理员权限：{}", if winapi::is_admin() { "是" } else { "否" });
    // 构造 GBK 编码的中文（模拟 DISM 输出）
    let gbk_text = "由于存在挂起的操作，无法完成该操作";
    // 用 Win32 WideCharToMultiByte 把中文转成 GBK 字节
    let wide: Vec<u16> = gbk_text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        let _ = std::mem::size_of::<SYSTEMTIME>();
    }
    // 用 Rust 内置的方式：直接把字符串的 GBK 字节硬编码（通过 codepage 转换）
    // 这里用 MultiByteToWideChar 的逆过程，调用 WaitCursor 不便，改用已知 GBK 字节序列
    let gbk_bytes: Vec<u8> = vec![
        0xD3,0xC9,0xD3,0xDA,0xB4,0xE6,0xD4,0xDA,0xB9,0xD2,0xC6,0xF0,0xB5,0xC4,
        0xB2,0xD9,0xD7,0xF7,0xA3,0xAC,0xCE,0xDE,0xB7,0xA8,0xCD,0xEA,0xB3,0xC9,
        0xB8,0xC3,0xB2,0xD9,0xD7,0xF7,
    ];
    let decoded = winapi::decode_output(&gbk_bytes);
    println!("DISM 中文解码测试：{}", decoded);
    if decoded == gbk_text {
        println!("[OK] GBK 中文解码正确，DISM 乱码问题已根治");
    } else {
        println!("[FAIL] 解码结果不符：{}", decoded);
    }
    // UTF-8 路径
    let utf8_ok = winapi::decode_output("中文测试 UTF-8".as_bytes());
    println!("UTF-8 解码测试：{}", utf8_ok);
}
