//! 「关于」窗口：版本信息 + 打赏支持（支付宝 / 微信收款码，均编译进 exe）。

use std::cell::RefCell;
use std::sync::Once;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontIndirectW, LoadBitmapW, COLOR_WINDOW, LOGFONTW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics,
    ICON_BIG, ICON_SMALL, IDC_ARROW, IMAGE_BITMAP, LoadCursorW, LoadIconW, RegisterClassW,
    SendMessageW, SetForegroundWindow, WNDCLASSW, WM_CLOSE, WM_DESTROY, WM_SETFONT, WM_SETICON,
    WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE, SM_CXSCREEN, SM_CYSCREEN, STM_SETIMAGE,
};

const ABOUT_CLASS: &str = "WinCleanAboutClass";
const IDI_APP_ICON: u16 = 1;
const IDB_WECHAT: u16 = 101;
const IDB_ALIPAY: u16 = 102;
const SS_BITMAP: u32 = 0x000E;
const SS_CENTERIMAGE: u32 = 0x0200;
const REGISTER_ONCE: Once = Once::new();

thread_local! {
    static ABOUT_STATE: RefCell<AboutState> = RefCell::new(AboutState { hwnd: std::ptr::null_mut() });
}

struct AboutState { hwnd: HWND }

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn as_resource(id: u16) -> *const u16 {
    id as usize as *const u16
}

pub unsafe fn open_about() {
    let existing = ABOUT_STATE.with(|s| s.borrow().hwnd);
    if !existing.is_null() {
        SetForegroundWindow(existing);
        return;
    }

    let hinstance = GetModuleHandleW(std::ptr::null());
    register_class(hinstance);
    let icon = LoadIconW(hinstance, as_resource(IDI_APP_ICON));

    let mut rect = RECT { left: 0, top: 0, right: 720, bottom: 640 };
    AdjustWindowRectEx(&mut rect, WS_OVERLAPPEDWINDOW, 0, 0);
    let win_w = rect.right - rect.left;
    let win_h = rect.bottom - rect.top;
    let pos_x = ((GetSystemMetrics(SM_CXSCREEN) - win_w) / 2).max(0);
    let pos_y = ((GetSystemMetrics(SM_CYSCREEN) - win_h) / 2).max(0);

    let title = wide("关于 Windows 清理工具");
    let hwnd = CreateWindowExW(
        0, wide(ABOUT_CLASS).as_ptr(), title.as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_VISIBLE,
        pos_x, pos_y, win_w, win_h,
        std::ptr::null_mut(), std::ptr::null_mut(), hinstance, std::ptr::null(),
    );
    if hwnd.is_null() { return; }
    SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, icon as LPARAM);
    SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, icon as LPARAM);
    ABOUT_STATE.with(|s| s.borrow_mut().hwnd = hwnd);

    let mut lf_title: LOGFONTW = std::mem::zeroed();
    for (i, c) in "微软雅黑".encode_utf16().take(31).enumerate() { lf_title.lfFaceName[i] = c; }
    lf_title.lfHeight = -22;
    lf_title.lfWeight = 700;
    let title_font = CreateFontIndirectW(&lf_title);

    let mut lf_body: LOGFONTW = std::mem::zeroed();
    for (i, c) in "微软雅黑".encode_utf16().take(31).enumerate() { lf_body.lfFaceName[i] = c; }
    lf_body.lfHeight = -16;
    let body_font = CreateFontIndirectW(&lf_body);

    create_text(hwnd, hinstance, 0, 20, 14, 680, 34, "关于 Windows 清理工具", title_font);
    create_text(hwnd, hinstance, 0, 20, 52, 680, 24, "版本 v2.8（Rust 原生版） — 单一原生 exe，双击即用", body_font);
    create_text(hwnd, hinstance, 0, 20, 78, 680, 24, "© 2026 南京众晨管理服务有限公司 版权所有", body_font);
    create_text(hwnd, hinstance, 0, 20, 108, 680, 24, "────────────────────────────────────────────────", body_font);
    create_text(hwnd, hinstance, 0, 20, 134, 680, 30, "打赏支持", title_font);

    // 收款码为编译进 exe 的 BITMAP 资源，与静态控件同尺寸，无需外部图片
    create_picture(hwnd, hinstance, IDB_WECHAT, 40, 172, 240, 326);
    create_picture(hwnd, hinstance, IDB_ALIPAY, 440, 172, 240, 360);
    create_text(hwnd, hinstance, 0, 40, 504, 240, 26, "微信收款码", body_font);
    create_text(hwnd, hinstance, 0, 440, 538, 240, 26, "支付宝收款码", body_font);
    create_text(hwnd, hinstance, 0, 20, 590, 680, 30, "感谢支持，打赏完全自愿", body_font);
}

unsafe fn register_class(hinstance: HINSTANCE) {
    REGISTER_ONCE.call_once(|| {
        let class_name = wide(ABOUT_CLASS);
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(about_wnd_proc);
        wc.hInstance = hinstance;
        wc.lpszClassName = class_name.as_ptr();
        wc.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        wc.hbrBackground = (COLOR_WINDOW + 1) as isize as *mut _;
        RegisterClassW(&wc);
    });
}

unsafe fn create_text(hwnd: HWND, hinstance: HINSTANCE, id: i32, x: i32, y: i32,
                      w: i32, h: i32, text: &str, font: *mut std::ffi::c_void) {
    let cls = wide("STATIC");
    let hctrl = CreateWindowExW(0, cls.as_ptr(), wide(text).as_ptr(), WS_CHILD | WS_VISIBLE,
        x, y, w, h, hwnd, id as isize as *mut _, hinstance, std::ptr::null());
    if !font.is_null() {
        SendMessageW(hctrl, WM_SETFONT, font as WPARAM, 1);
    }
}

unsafe fn create_picture(hwnd: HWND, hinstance: HINSTANCE, resid: u16,
                         x: i32, y: i32, w: i32, h: i32) -> HWND {
    let cls = wide("STATIC");
    let hctrl = CreateWindowExW(0, cls.as_ptr(), std::ptr::null(),
        WS_CHILD | WS_VISIBLE | SS_BITMAP | SS_CENTERIMAGE,
        x, y, w, h, hwnd, std::ptr::null_mut(), hinstance, std::ptr::null());
    let bitmap = LoadBitmapW(hinstance, as_resource(resid));
    if !bitmap.is_null() {
        SendMessageW(hctrl, STM_SETIMAGE, IMAGE_BITMAP as WPARAM, bitmap as LPARAM);
    }
    hctrl
}

unsafe extern "system" fn about_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => { DestroyWindow(hwnd); 0 }
        WM_DESTROY => {
            ABOUT_STATE.with(|s| s.borrow_mut().hwnd = std::ptr::null_mut());
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
