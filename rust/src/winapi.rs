//! Win32 常用封装：UTF-16 路径、进程执行、管理员检测、输出捕获。
//! 所有路径以 Vec<u16> 传递，彻底避免 GBK/UTF-8 编码问题。
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::System::Threading::*;

/// &str / &Path -> UTF-16（末尾补 0）
pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

/// UTF-16 -> String
pub fn from_wide(wide: &[u16]) -> String {
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

/// Path -> UTF-16（末尾补 0）
pub fn path_to_wide(p: &Path) -> Vec<u16> {
    to_wide(&p.to_string_lossy())
}

/// UTF-16 -> PathBuf
pub fn wide_to_path(wide: &[u16]) -> PathBuf {
    PathBuf::from(OsString::from_wide(wide))
}

/// 是否管理员
pub fn is_admin() -> bool {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation: TOKEN_ELEVATION = std::mem::zeroed();
        let mut size: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut std::ffi::c_void,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// 以管理员权限重启自身（ShellExecuteW "runas"）
pub fn restart_as_admin() -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let exe = std::env::current_exe().unwrap_or_default();
    let file = path_to_wide(&exe);
    let verb = to_wide("runas");
    let ret = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    ret as isize > 32
}

const SW_SHOWNORMAL: i32 = 1;

/// 执行命令并捕获输出（stdout+stderr）。
/// Windows 下外部命令输出按系统 ANSI 代码页(GBK)编码，这里用 UTF-8 解码优先、
/// 失败回退 GBK 的方式，从根本上避免乱码。
pub fn run_command(program: &str, args: &[&str]) -> (i32, String) {
    let output = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match output {
        Ok(out) => {
            let mut bytes = out.stdout;
            bytes.extend_from_slice(&out.stderr);
            let text = decode_output(&bytes);
            (out.status.code().unwrap_or(-1), text)
        }
        Err(e) => (-1, format!("执行失败：{}", e)),
    }
}

/// 解码外部命令输出：UTF-8 优先（Rust 程序自身输出），否则 GBK（系统命令）。
pub fn decode_output(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        // 检测典型乱码字符（GBK 被 UTF-8 误解码会产生希腊/西里尔/阿拉伯等）
        if !has_mojibake(s) {
            return s.to_string();
        }
    }
    decode_gbk(bytes)
}

fn has_mojibake(s: &str) -> bool {
    s.chars().any(|c| {
        let u = c as u32;
        (0x0100..=0x02ff).contains(&u)   // 拉丁扩展
            || (0x0370..=0x08ff).contains(&u) // 希腊/西里尔/希伯来/阿拉伯
            || u == 0xfffd
    })
}

/// GBK 解码（用 Win32 MultiByteToWideChar，无需第三方 crate）
fn decode_gbk(bytes: &[u8]) -> String {
    unsafe {
        let len = MultiByteToWideChar(936, 0, bytes.as_ptr() as *const i8, bytes.len() as i32, std::ptr::null_mut(), 0);
        if len <= 0 {
            return String::from_utf8_lossy(bytes).to_string();
        }
        let mut buf = vec![0u16; len as usize];
        MultiByteToWideChar(936, 0, bytes.as_ptr() as *const i8, bytes.len() as i32, buf.as_mut_ptr(), len);
        from_wide(&buf)
    }
}

extern "system" {
    fn MultiByteToWideChar(
        codepage: u32,
        flags: u32,
        input: *const i8,
        input_len: i32,
        output: *mut u16,
        output_len: i32,
    ) -> i32;
}

/// UTF-8 编码文本（供 Rust 子进程输出，GUI 侧 UTF-8 解码即可）
pub fn utf8_bytes(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}
