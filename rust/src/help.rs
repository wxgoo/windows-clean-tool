//! 内嵌 README 的使用说明窗口：左侧目录树，右侧章节正文。
//! README 通过 include_str! 在编译期嵌入 exe，运行时不依赖外部文件。

use std::cell::RefCell;
use std::sync::Once;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateFontIndirectW, LOGFONTW};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    HTREEITEM, ICC_TREEVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
    EM_SETSEL, NMHDR, NMTREEVIEWW, TVIF_PARAM, TVIF_TEXT, TVINSERTSTRUCTW, TVITEMW,
    TVI_LAST, TVI_ROOT, TVN_SELCHANGEDW, TVM_EXPAND, TVM_INSERTITEMW,
    TVS_HASBUTTONS, TVS_HASLINES, TVS_LINESATROOT, TVS_NOHSCROLL, TVS_SHOWSELALWAYS, TVE_EXPAND,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow,
    ES_MULTILINE, ES_READONLY, GetSystemMetrics, ICON_BIG, ICON_SMALL, IDC_ARROW,
    LoadCursorW, LoadIconW, RegisterClassW, SendMessageW, SetForegroundWindow,
    SetWindowTextW, WNDCLASSW, WM_CLOSE, WM_DESTROY, WM_NOTIFY, WM_SETFONT, WM_SETICON,
    WS_CHILD, WS_EX_CLIENTEDGE, WS_OVERLAPPEDWINDOW, WS_VISIBLE, WS_VSCROLL,
    SM_CXSCREEN, SM_CYSCREEN,
};

/// 编译期嵌入的项目说明文档（UTF-8，无需外部文件）
const README_MD: &str = include_str!("../../README.md");
const HELP_CLASS: &str = "WinCleanHelpClass";
const ID_TREE: i32 = 5001;
const ID_CONTENT: i32 = 5002;
const IDI_APP_ICON: u16 = 1;
static REGISTER_ONCE: Once = Once::new();

thread_local! {
    static HELP_STATE: RefCell<HelpState> = RefCell::new(HelpState::new());
}

struct HelpState {
    hwnd: HWND,
    tree: HWND,
    content: HWND,
    sections: Vec<Section>,
    items: Vec<HTREEITEM>,
}

impl HelpState {
    fn new() -> Self {
        Self {
            hwnd: std::ptr::null_mut(), tree: std::ptr::null_mut(),
            content: std::ptr::null_mut(), sections: Vec::new(), items: Vec::new(),
        }
    }
}

#[derive(Clone)]
struct Section {
    title: String,
    level: usize,
    body: String,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn as_icon_resource(id: u16) -> *const u16 {
    id as usize as *const u16
}

/// 把 README 的 Markdown 标题解析为「章节树」，正文保留原始行。
fn parse_sections() -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    let mut current: Option<Section> = None;
    for raw in README_MD.lines() {
        let line = raw.trim_start_matches('\u{feff}');
        let trimmed = line.trim_start();
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=3).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
            if let Some(sec) = current.take() { sections.push(sec); }
            current = Some(Section {
                title: trimmed[hashes + 1..].trim().to_string(),
                level: hashes,
                body: String::new(),
            });
            continue;
        }
        if let Some(ref mut sec) = current {
            sec.body.push_str(line);
            sec.body.push('\n');
        }
    }
    if let Some(sec) = current { sections.push(sec); }
    sections
}

/// 去掉行内 Markdown 标记，转成适合只读编辑区显示的纯文本。
fn plain_line(line: &str) -> String {
    let mut s = line.trim_end().replace("**", "").replace('`', "");
    if s.starts_with("```") { return String::new(); }
    // 表格分隔行（| --- | --- |）在纯文本里没有意义
    if s.starts_with("|") && s.chars().all(|c| c == '|' || c == '-' || c == ':' || c == ' ') {
        return String::new();
    }
    if let Some(rest) = s.strip_prefix("> ") {
        s = format!("  › {}", rest);
    }
    s
}

/// 渲染一章：标题 + 分隔线 + 正文。
fn render_section(sec: &Section) -> String {
    let mut out = String::new();
    out.push_str(&sec.title);
    out.push_str("\r\n");
    out.push_str(&"─".repeat(46));
    out.push_str("\r\n\r\n");
    for line in sec.body.lines().skip_while(|l| l.trim().is_empty()) {
        let text = plain_line(line);
        if text.is_empty() && line.trim().is_empty() {
            out.push_str("\r\n");
            continue;
        }
        out.push_str(&text);
        out.push_str("\r\n");
    }
    out
}

/// 供主窗口调用：打开（或置前）使用说明窗口。
pub unsafe fn open_help() {
    let mut icc: INITCOMMONCONTROLSEX = std::mem::zeroed();
    icc.dwSize = std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32;
    icc.dwICC = ICC_TREEVIEW_CLASSES;
    InitCommonControlsEx(&icc);

    let existing = HELP_STATE.with(|s| s.borrow().hwnd);
    if !existing.is_null() {
        SetForegroundWindow(existing);
        return;
    }

    let hinstance = GetModuleHandleW(std::ptr::null());
    register_class(hinstance);
    let icon = LoadIconW(hinstance, as_icon_resource(IDI_APP_ICON));

    // 客户区 1000x700，按标题栏/边框反算窗口总尺寸并居中
    let mut rect = RECT { left: 0, top: 0, right: 1000, bottom: 700 };
    AdjustWindowRectEx(&mut rect, WS_OVERLAPPEDWINDOW, 0, 0);
    let win_w = rect.right - rect.left;
    let win_h = rect.bottom - rect.top;
    let pos_x = ((GetSystemMetrics(SM_CXSCREEN) - win_w) / 2).max(0);
    let pos_y = ((GetSystemMetrics(SM_CYSCREEN) - win_h) / 2).max(0);

    let title = wide("使用说明 — Windows 清理工具");
    let hwnd = CreateWindowExW(
        0, wide(HELP_CLASS).as_ptr(), title.as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_VISIBLE,
        pos_x, pos_y, win_w, win_h,
        std::ptr::null_mut(), std::ptr::null_mut(), hinstance, std::ptr::null(),
    );
    if hwnd.is_null() { return; }
    SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, icon as LPARAM);
    SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, icon as LPARAM);

    let mut ui_font: LOGFONTW = std::mem::zeroed();
    for (i, c) in "微软雅黑".encode_utf16().take(31).enumerate() { ui_font.lfFaceName[i] = c; }
    ui_font.lfHeight = -14;
    let font = CreateFontIndirectW(&ui_font);

    let tree = CreateWindowExW(
        WS_EX_CLIENTEDGE, wide("SysTreeView32").as_ptr(), wide("").as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_VSCROLL
            | TVS_HASLINES | TVS_HASBUTTONS | TVS_LINESATROOT | TVS_SHOWSELALWAYS | TVS_NOHSCROLL,
        12, 12, 300, 676, hwnd, ID_TREE as isize as *mut _, hinstance, std::ptr::null(),
    );
    SendMessageW(tree, WM_SETFONT, font as WPARAM, 1);

    let content = CreateWindowExW(
        WS_EX_CLIENTEDGE, wide("EDIT").as_ptr(), wide("").as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_VSCROLL | (ES_MULTILINE as u32) | (ES_READONLY as u32),
        324, 12, 664, 676, hwnd, ID_CONTENT as isize as *mut _, hinstance, std::ptr::null(),
    );
    SendMessageW(content, WM_SETFONT, font as WPARAM, 1);

    let sections = parse_sections();
    HELP_STATE.with(|s| {
        let mut b = s.borrow_mut();
        b.hwnd = hwnd; b.tree = tree; b.content = content;
        b.sections = sections.clone(); b.items.clear();
    });

    // 插入目录树：一级为根节点，二级挂一级，三级挂二级
    let mut last_l1: HTREEITEM = 0;
    let mut last_l2: HTREEITEM = 0;
    for (idx, sec) in sections.iter().enumerate() {
        let parent = match sec.level {
            1 => TVI_ROOT,
            2 => last_l1,
            _ => last_l2,
        };
        let item = insert_tree_item(tree, parent, &sec.title, idx);
        match sec.level {
            1 => { last_l1 = item; last_l2 = 0; }
            2 => { last_l2 = item; }
            _ => {}
        }
        HELP_STATE.with(|s| s.borrow_mut().items.push(item));
    }
    // 展开所有根节点
    let roots = HELP_STATE.with(|s| {
        let b = s.borrow();
        b.items.iter().copied().filter(|h| *h != 0).collect::<Vec<_>>()
    });
    for h in roots {
        SendMessageW(tree, TVM_EXPAND, TVE_EXPAND as WPARAM, h as LPARAM);
    }
    // 默认显示第一节
    show_section(0);
}

unsafe fn register_class(hinstance: *mut std::ffi::c_void) {
    REGISTER_ONCE.call_once(|| {
        let class_name = wide(HELP_CLASS);
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(help_wnd_proc);
        wc.hInstance = hinstance;
        wc.lpszClassName = class_name.as_ptr();
        wc.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        wc.hbrBackground = (windows_sys::Win32::Graphics::Gdi::COLOR_WINDOW + 1) as isize as *mut _;
        RegisterClassW(&wc);
    });
}

unsafe fn insert_tree_item(tree: HWND, parent: HTREEITEM, text: &str, idx: usize) -> HTREEITEM {
    let mut label = wide(text);
    let mut item: TVITEMW = std::mem::zeroed();
    item.mask = TVIF_TEXT | TVIF_PARAM;
    item.pszText = label.as_mut_ptr();
    item.lParam = idx as isize;
    let mut insert: TVINSERTSTRUCTW = std::mem::zeroed();
    insert.hParent = parent;
    insert.hInsertAfter = TVI_LAST;
    insert.Anonymous.item = item;
    SendMessageW(tree, TVM_INSERTITEMW, 0, &insert as *const _ as LPARAM) as HTREEITEM
}

unsafe fn show_section(idx: usize) {
    let (text, edit) = HELP_STATE.with(|s| {
        let b = s.borrow();
        let text = b.sections.get(idx).map(render_section).unwrap_or_default();
        (text, b.content)
    });
    if !edit.is_null() {
        SetWindowTextW(edit, wide(&text).as_ptr());
        SendMessageW(edit, EM_SETSEL, 0, 0);
    }
}

unsafe extern "system" fn help_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NOTIFY => {
            let hdr = lparam as *const NMHDR;
            if !hdr.is_null() && (*hdr).code == TVN_SELCHANGEDW {
                let ntv = lparam as *const NMTREEVIEWW;
                let idx = (*ntv).itemNew.lParam as usize;
                show_section(idx);
            }
            0
        }
        WM_CLOSE => { DestroyWindow(hwnd); 0 }
        WM_DESTROY => {
            HELP_STATE.with(|s| s.borrow_mut().hwnd = std::ptr::null_mut());
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
