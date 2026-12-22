//! 原生 Win32 GUI：主窗口、重要提示、选项区、预设、执行/扫描、输出区、管理员状态。
//! 零第三方 GUI 依赖，单文件 exe。
use crate::cleaner::{Logger, Quarantine};
use crate::modules;
use crate::opts::{Opts, OPTION_SPEC};
use crate::winapi;
use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontIndirectW, GetStockObject, SetBkMode, SetTextColor,
    DEFAULT_GUI_FONT, HFONT, HDC, LOGFONTW, TRANSPARENT, WHITE_BRUSH, COLOR_WINDOW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::BST_CHECKED;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, BM_GETCHECK, BM_SETCHECK, GetSystemMetrics,
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW,
    LB_ADDSTRING, LB_GETCOUNT, LB_SETTOPINDEX, LBS_HASSTRINGS, LBS_NOINTEGRALHEIGHT,
    LBS_USETABSTOPS,
    LoadCursorW, LoadIconW, PostMessageW, PostQuitMessage, RegisterClassW, SendMessageW,
    SetWindowTextW, TranslateMessage, CW_USEDEFAULT, ICON_BIG, ICON_SMALL, IDC_ARROW, MSG,
    WNDCLASSW, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_DESTROY, WM_SETFONT, WM_SETICON,
    WM_USER, WS_CHILD, WS_EX_CLIENTEDGE, WS_HSCROLL, WS_OVERLAPPEDWINDOW, WS_VISIBLE, WS_VSCROLL,
    BS_AUTOCHECKBOX, BS_GROUPBOX, BS_PUSHBUTTON, SM_CXSCREEN, SM_CYSCREEN,
};

const VERSION: &str = "2.8";
const ID_STATUS: i32 = 1001;
const ID_RUN: i32 = 1003;
const ID_STRESS: i32 = 1004;
const ID_STOP: i32 = 1005;
const ID_PRESET_BASE: i32 = 1100;
const ID_CHK_BASE: i32 = 2000;
const ID_EDIT_OUT: i32 = 3001;
const ID_ADMIN_BTN: i32 = 4001;
const ID_HELP_BTN: i32 = 4002;
const ID_ABOUT_BTN: i32 = 4003;
const IDI_APP_ICON: u16 = 1;
const WM_WORK_DONE: u32 = WM_USER + 1;
const WM_APPEND_LINE: u32 = WM_USER + 2;

// 控件样式常量（BS_*/LBS_* 是 i32，转 u32 供 CreateWindowExW 使用）
const STYLE_CHECKBOX: u32 = BS_AUTOCHECKBOX as u32;
const STYLE_GROUPBOX: u32 = BS_GROUPBOX as u32;
const STYLE_BUTTON: u32 = BS_PUSHBUTTON as u32;
// 输出区改用 LISTBOX：每行是独立条目，彻底解决 EDIT 重载时重叠/滚动发黑
const STYLE_LISTBOX: u32 = (LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT | LBS_USETABSTOPS) as u32;

thread_local! {
    static STATE: RefCell<GuiState> = RefCell::new(GuiState::new());
}

struct GuiState {
    hwnd: HWND,
    opts: Opts,
    chk_hwnds: Vec<HWND>,
    out_hwnd: HWND,
    status_hwnd: HWND,
    running: bool,
    tx: Option<Sender<String>>,
}

impl GuiState {
    fn new() -> Self {
        Self {
            hwnd: std::ptr::null_mut(), opts: Opts::new(), chk_hwnds: Vec::new(),
            out_hwnd: std::ptr::null_mut(), status_hwnd: std::ptr::null_mut(),
            running: false, tx: None,
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn as_menu(id: i32) -> *mut std::ffi::c_void {
    id as isize as *mut std::ffi::c_void
}

fn as_icon_resource(id: u16) -> *const u16 {
    id as usize as *const u16
}

pub fn run_gui() {
    unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let class_name = wide("WinCleanRustClass");
        let app_icon = LoadIconW(hinstance, as_icon_resource(IDI_APP_ICON));
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wnd_proc);
        wc.hInstance = hinstance;
        wc.lpszClassName = class_name.as_ptr();
        wc.hIcon = app_icon;
        wc.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        wc.hbrBackground = (COLOR_WINDOW + 1) as isize as *mut std::ffi::c_void;
        RegisterClassW(&wc);

        let title = wide(&format!(
            "Windows 清理工具 v{}（Rust 原生版）{}",
            VERSION,
            if winapi::is_admin() { "  【管理员】" } else { "" }
        ));
        // 按客户区 1000x940 反算窗口总尺寸，确保日志区底边不被裁切。
        // CreateWindowExW 的宽高含标题栏与边框，直接填 940 会使客户区不足。
        let mut rect = RECT { left: 0, top: 0, right: 1000, bottom: 940 };
        AdjustWindowRectEx(&mut rect, WS_OVERLAPPEDWINDOW, 0, 0);
        let win_w = rect.right - rect.left;
        let win_h = rect.bottom - rect.top;
        // 屏幕居中，避免窗口（尤其放大后）偏出屏幕导致内容被裁。
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let pos_x = ((screen_w - win_w) / 2).max(0);
        let pos_y = ((screen_h - win_h) / 2).max(0);
        let hwnd = CreateWindowExW(
            0, class_name.as_ptr(), title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            pos_x, pos_y, win_w, win_h,
            std::ptr::null_mut(), std::ptr::null_mut(), hinstance, std::ptr::null(),
        );
        if hwnd.is_null() { return; }

        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, app_icon as LPARAM);
        SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, app_icon as LPARAM);

        STATE.with(|s| s.borrow_mut().hwnd = hwnd);
        create_controls(hwnd, hinstance);
        update_checkboxes();
        update_admin_status();
        if winapi::is_admin() {
            append_output("管理员状态：已以管理员身份运行，全部清理功能可用。\r\n");
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe fn create_controls(hwnd: HWND, hinstance: HINSTANCE) {
    // 粗体字体（提示区）
    let mut lf: LOGFONTW = std::mem::zeroed();
    for (i, c) in "微软雅黑".encode_utf16().take(31).enumerate() { lf.lfFaceName[i] = c; }
    lf.lfHeight = 20;
    lf.lfWeight = 700;
    let bold_font = CreateFontIndirectW(&lf);

    // 输出框专用字体：固定 12px 高度，避免默认字体在高 DPI 下行距小于字高导致重叠/滚动发黑
    let mut lf_out: LOGFONTW = std::mem::zeroed();
    for (i, c) in "微软雅黑".encode_utf16().take(31).enumerate() { lf_out.lfFaceName[i] = c; }
    lf_out.lfHeight = -12;
    lf_out.lfWeight = 400;
    let out_font = CreateFontIndirectW(&lf_out);

    let status_hwnd = create_static(hwnd, hinstance, ID_STATUS, 16, 12, 950, 48, "", bold_font);
    STATE.with(|s| s.borrow_mut().status_hwnd = status_hwnd);
    create_static(hwnd, hinstance, 0, 16, 66, 950, 24,
        "推荐流程：① 清理选项 用「一键预设」或逐项勾选 → ② 扫描预览 → ③ 开始清理（真实执行，请先备份重要数据）",
        std::ptr::null_mut());

    create_button(hwnd, hinstance, ID_PRESET_BASE, 16, 100, 150, 30, "预设：温和");
    create_button(hwnd, hinstance, ID_PRESET_BASE + 1, 174, 100, 150, 30, "预设：标准");
    create_button(hwnd, hinstance, ID_PRESET_BASE + 2, 332, 100, 150, 30, "预设：深度");
    create_button(hwnd, hinstance, ID_PRESET_BASE + 3, 490, 100, 130, 30, "全不选");
    create_button(hwnd, hinstance, ID_ADMIN_BTN, 628, 100, 170, 30, "以管理员身份重启");
    create_button(hwnd, hinstance, ID_HELP_BTN, 804, 100, 80, 30, "使用说明");
    create_button(hwnd, hinstance, ID_ABOUT_BTN, 890, 100, 76, 30, "关于");

    let btn_cls = wide("BUTTON");
    let group = wide("清理选项（勾选项会传给清理引擎）");
    CreateWindowExW(0, btn_cls.as_ptr(), group.as_ptr(),
        WS_CHILD | WS_VISIBLE | STYLE_GROUPBOX, 16, 140, 950, 430,
        hwnd, std::ptr::null_mut(), hinstance, std::ptr::null());

    let mut chks = Vec::new();
    let total = OPTION_SPEC.len();
    let per_col = (total + 1) / 2;
    for (i, (_, _, label, _)) in OPTION_SPEC.iter().enumerate() {
        let col = (i / per_col) as i32;
        let row = (i % per_col) as i32;
        let x = 30 + col * 470;
        let y = 168 + row * 22;
        let text = wide(label);
        let h = CreateWindowExW(0, btn_cls.as_ptr(), text.as_ptr(),
            WS_CHILD | WS_VISIBLE | STYLE_CHECKBOX, x, y, 460, 22,
            hwnd, as_menu(ID_CHK_BASE + i as i32), hinstance, std::ptr::null());
        SendMessageW(h, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as WPARAM, 1);
        chks.push(h);
    }
    STATE.with(|s| s.borrow_mut().chk_hwnds = chks);

    create_button(hwnd, hinstance, ID_STRESS, 16, 580, 140, 32, "扫描预览（安全）");
    create_button(hwnd, hinstance, ID_RUN, 164, 580, 150, 32, "开始清理（真实）");
    create_button(hwnd, hinstance, ID_STOP, 322, 580, 100, 32, "停止");

    let list_cls = wide("LISTBOX");
    let list = CreateWindowExW(WS_EX_CLIENTEDGE, list_cls.as_ptr(), wide("").as_ptr(),
        WS_CHILD | WS_VISIBLE | STYLE_LISTBOX | WS_VSCROLL | WS_HSCROLL,
        16, 622, 950, 290, hwnd, as_menu(ID_EDIT_OUT), hinstance, std::ptr::null());
    SendMessageW(list, WM_SETFONT, out_font as WPARAM, 1);
    STATE.with(|s| s.borrow_mut().out_hwnd = list);
}

unsafe fn create_static(hwnd: HWND, hinstance: HINSTANCE, id: i32, x: i32, y: i32,
                        w: i32, h: i32, text: &str, font: HFONT) -> HWND {
    let cls = wide("STATIC");
    let hw = CreateWindowExW(0, cls.as_ptr(), wide(text).as_ptr(), WS_CHILD | WS_VISIBLE,
        x, y, w, h, hwnd, as_menu(id), hinstance, std::ptr::null());
    if !font.is_null() { SendMessageW(hw, WM_SETFONT, font as WPARAM, 1); }
    hw
}

unsafe fn create_button(hwnd: HWND, hinstance: HINSTANCE, id: i32, x: i32, y: i32,
                        w: i32, h: i32, text: &str) {
    let cls = wide("BUTTON");
    let hw = CreateWindowExW(0, cls.as_ptr(), wide(text).as_ptr(),
        WS_CHILD | WS_VISIBLE | STYLE_BUTTON, x, y, w, h,
        hwnd, as_menu(id), hinstance, std::ptr::null());
    SendMessageW(hw, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as WPARAM, 1);
}

unsafe fn update_checkboxes() {
    // 先取出状态和句柄，释放 RefCell 借用后再发消息：
    // SendMessageW 可能触发 WM_CTLCOLORSTATIC 等嵌套消息，借着 borrow 会重入 panic。
    let (states, hwnds) = STATE.with(|s| {
        let b = s.borrow();
        let states: Vec<bool> = OPTION_SPEC.iter().map(|(key, _, _, _)| b.opts.get(key)).collect();
        (states, b.chk_hwnds.clone())
    });
    for (i, checked) in states.iter().enumerate() {
        if i < hwnds.len() {
            let state = if *checked { BST_CHECKED } else { 0 };
            SendMessageW(hwnds[i], BM_SETCHECK, state as WPARAM, 1);
        }
    }
}

unsafe fn update_admin_status() {
    let admin = winapi::is_admin();
    let text = if admin {
        "【管理员模式】✓ 已以管理员身份运行 — 可完整清理系统组件、卸载应用与写入 hosts。"
    } else {
        "【普通模式】⚠ 当前不是管理员 — 部分功能（DISM、卸载应用、hosts 拦截）将跳过。建议点击右上角「以管理员身份重启」。"
    };
    let hwnd = STATE.with(|s| s.borrow().status_hwnd);
    if !hwnd.is_null() {
        SetWindowTextW(hwnd, wide(text).as_ptr());
    }
}

unsafe fn append_output(text: &str) {
    let list = STATE.with(|s| s.borrow().out_hwnd);
    if list.is_null() { return; }
    // LISTBOX 每行独立成项，避免 EDIT 在大量日志下重叠、滚动发黑
    for line in text.lines() {
        if line.is_empty() { continue; }
        let w = wide(line);
        SendMessageW(list, LB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }
    let count = SendMessageW(list, LB_GETCOUNT, 0, 0);
    if count > 0 {
        SendMessageW(list, LB_SETTOPINDEX, (count - 1) as WPARAM, 0);
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_DESTROY => { PostQuitMessage(0); 0 }
        WM_CTLCOLORSTATIC => {
            let hdc = wparam as HDC;
            let ctrl = lparam as HWND;
            let is_status = STATE.with(|s| s.borrow().status_hwnd == ctrl);
            // 管理员状态用绿色，普通模式用橙色，一眼可辨
            let color = if is_status {
                if winapi::is_admin() { 0x00008000u32 } else { 0x0000C0FFu32 }
            } else {
                0u32
            };
            SetTextColor(hdc, color);
            SetBkMode(hdc, TRANSPARENT as i32);
            GetStockObject(WHITE_BRUSH) as LRESULT
        }
        WM_APPEND_LINE => {
            let p = lparam as *mut String;
            if !p.is_null() {
                let line = Box::from_raw(p);
                append_output(&format!("{}\r\n", line));
            }
            0
        }
        WM_WORK_DONE => {
            STATE.with(|s| s.borrow_mut().running = false);
            append_output("\r\n=== 执行完成 ===\r\n");
            0
        }
        WM_COMMAND => { handle_command((wparam & 0xffff) as i32); 0 }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn handle_command(id: i32) {
    if id >= ID_CHK_BASE && id < ID_CHK_BASE + OPTION_SPEC.len() as i32 {
        let idx = (id - ID_CHK_BASE) as usize;
        // 不要在持有 borrow_mut 时向控件发消息，避免嵌套消息重入 RefCell。
        let hwnd = STATE.with(|s| s.borrow().chk_hwnds.get(idx).copied().unwrap_or(std::ptr::null_mut()));
        let checked = SendMessageW(hwnd, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
        STATE.with(|s| {
            s.borrow_mut().opts.values.insert(OPTION_SPEC[idx].0.to_string(), checked);
        });
        return;
    }
    if id >= ID_PRESET_BASE && id <= ID_PRESET_BASE + 3 {
        let preset = (id - ID_PRESET_BASE) as usize;
        let (states, hwnds) = STATE.with(|s| {
            let mut b = s.borrow_mut();
            b.opts.apply_preset(preset);
            let states: Vec<bool> = OPTION_SPEC.iter().map(|(key, _, _, _)| b.opts.get(key)).collect();
            (states, b.chk_hwnds.clone())
        });
        for (i, checked) in states.iter().enumerate() {
            if i < hwnds.len() {
                let state = if *checked { BST_CHECKED } else { 0 };
                SendMessageW(hwnds[i], BM_SETCHECK, state as WPARAM, 1);
            }
        }
        return;
    }
    match id {
        ID_ADMIN_BTN => {
            if !winapi::is_admin() {
                if winapi::restart_as_admin() {
                    // 已拉起管理员进程，关闭当前普通权限窗口，避免出现两个窗口
                    let main_hwnd = STATE.with(|s| s.borrow().hwnd);
                    if !main_hwnd.is_null() {
                        PostMessageW(main_hwnd, WM_CLOSE, 0, 0);
                    } else {
                        PostQuitMessage(0);
                    }
                } else {
                    append_output("提权失败，请右键 exe 选择「以管理员身份运行」。\r\n");
                }
            }
        }
        ID_HELP_BTN => crate::help::open_help(),
        ID_ABOUT_BTN => crate::about::open_about(),
        ID_STRESS => start_work(false),
        ID_RUN => start_work(true),
        ID_STOP => append_output("执行在后台线程运行，完成后会自动提示。\r\n"),
        _ => {}
    }
}

unsafe fn start_work(execute: bool) {
    let already = STATE.with(|s| s.borrow().running);
    if already { append_output("正在执行中，请稍候...\r\n"); return; }
    STATE.with(|s| s.borrow_mut().running = true);

    let opts = STATE.with(|s| s.borrow().opts.clone());
    let hwnd_val = STATE.with(|s| s.borrow().hwnd as usize);
    let (tx, rx): (Sender<String>, Receiver<String>) = mpsc::channel();
    STATE.with(|s| s.borrow_mut().tx = Some(tx));
    thread::spawn(move || worker(opts, execute, hwnd_val, rx));
}

fn worker(opts: Opts, execute: bool, hwnd_val: usize, _rx: Receiver<String>) {
    let mut log = Logger::with_gui(hwnd_val);
    let hwnd = hwnd_val as *mut std::ffi::c_void;
    log.step(if execute { "开始清理（真实执行）" } else { "扫描预览（不删除任何东西）" });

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
    log.ok("全部完成");
    unsafe { PostMessageW(hwnd, WM_WORK_DONE, 0, 0); }
}
