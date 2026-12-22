#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_core;
mod image;
mod preview;
mod richedit;
mod ruler;

use app_core::{DocKind, WindowSetting};
use richedit::*;
use ruler::{RulerMetrics, RULER_CHANGED, RULER_ID};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::ffi::c_void;
use std::fs;
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SYSTEMTIME, WPARAM,
};
use windows_sys::Win32::Globalization::{MultiByteToWideChar, CP_ACP};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, CreateFontW, CreatePen, CreateSolidBrush, DeleteDC, DeleteObject,
    DrawFocusRect, DrawTextW, Ellipse, EndPaint, EnumFontFamiliesExW, FillRect, GetDC,
    GetDeviceCaps, GetMonitorInfoW, GetSysColorBrush, InvalidateRect, LineTo, MonitorFromRect,
    MoveToEx, ReleaseDC, SelectObject, SetBkMode, SetTextColor, UpdateWindow, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, FW_BOLD, FW_NORMAL, HDC, HFONT, HGDIOBJ, HORZRES,
    LOGFONTW, LOGPIXELSX, LOGPIXELSY, MONITORINFO, MONITOR_DEFAULTTONULL, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, PS_SOLID, TEXTMETRICW, TRANSPARENT, VERTRES,
};
use windows_sys::Win32::Storage::Xps::{EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows_sys::Win32::System::Ole::OleInitialize;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, ShowScrollBar, BST_CHECKED, BST_UNCHECKED, ICC_BAR_CLASSES,
    ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, NMHDR, SBARS_SIZEGRIP, SB_SETPARTS, SB_SETTEXTW,
    TBM_SETLINESIZE, TBM_SETPAGESIZE, TBM_SETPOS, TBM_SETRANGE, TBS_HORZ, TBS_NOTICKS,
};
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED};
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const MAIN_CLASS: &str = "PadrsMain";
const FIND_CLASS: &str = "PadrsFind";
const WINDOW_TITLE: &str = "Padrs";

// Menu commands.
const ID_FILE_NEW: u32 = 101;
const ID_FILE_OPEN: u32 = 102;
const ID_FILE_SAVE: u32 = 103;
const ID_FILE_SAVE_AS: u32 = 104;
const ID_FILE_PRINT: u32 = 105;
const ID_FILE_EXIT: u32 = 106;
const ID_FILE_PRINT_PREVIEW: u32 = 107;

const ID_EDIT_UNDO: u32 = 201;
const ID_EDIT_REDO: u32 = 202;
const ID_EDIT_CUT: u32 = 203;
const ID_EDIT_COPY: u32 = 204;
const ID_EDIT_PASTE: u32 = 205;
const ID_EDIT_CLEAR: u32 = 206;
const ID_EDIT_SELECT_ALL: u32 = 207;
const ID_EDIT_FIND: u32 = 208;
const ID_EDIT_FIND_NEXT: u32 = 209;
const ID_EDIT_REPLACE: u32 = 210;

const ID_VIEW_WORD_WRAP: u32 = 301;
const ID_VIEW_ZOOM_100: u32 = 302;
const ID_VIEW_ZOOM_125: u32 = 303;
const ID_VIEW_ZOOM_150: u32 = 304;

const ID_INSERT_DATETIME: u32 = 401;
const ID_INSERT_PICTURE: u32 = 511;

const ID_FORMAT_FONT: u32 = 501;
const ID_CHAR_BOLD: u32 = 503;
const ID_CHAR_ITALIC: u32 = 504;
const ID_CHAR_UNDERLINE: u32 = 505;
const ID_CHAR_STRIKE: u32 = 506;
const ID_PARA_LEFT: u32 = 507;
const ID_PARA_CENTER: u32 = 508;
const ID_PARA_RIGHT: u32 = 509;
const ID_INSERT_BULLET: u32 = 510;

const ID_HELP_ABOUT: u32 = 601;

// Page margins and recent files.
const ID_MARGIN_BASE: u32 = 720;
const ID_RECENT_BASE: u32 = 760;
const ID_RECENT_CLEAR: u32 = 758;
const RECENT_MAX: usize = 8;
const MARGIN_OPTIONS: [i32; 4] = [720, 1080, 1440, 1800];
const DEFAULT_PAGE_MARGIN: i32 = 720;
const PAGE_WIDTH_TWIPS: i32 = 12240;

// Accessibility tab and help buttons.
const ID_TAB_FILE: u32 = 901;
const ID_TAB_HOME: u32 = 902;
const ID_TAB_VIEW: u32 = 903;

// Toolbar controls.
const IDC_TOOL_NEW: u32 = 1001;
const IDC_TOOL_OPEN: u32 = 1002;
const IDC_TOOL_SAVE: u32 = 1003;
const IDC_FONT_COMBO: u32 = 1010;
const IDC_SIZE_COMBO: u32 = 1011;
const IDC_BTN_BOLD: u32 = 1020;
const IDC_BTN_ITALIC: u32 = 1021;
const IDC_BTN_UNDERLINE: u32 = 1022;
const IDC_BTN_STRIKE: u32 = 1023;
const IDC_BTN_LEFT: u32 = 1024;
const IDC_BTN_CENTER: u32 = 1025;
const IDC_BTN_RIGHT: u32 = 1026;
const IDC_BTN_BULLET: u32 = 1028;
const IDC_BTN_FIND: u32 = 1030;
const IDC_BTN_REPLACE: u32 = 1031;
const IDC_BTN_SELECT_ALL: u32 = 1032;
const IDC_BTN_DATETIME: u32 = 1033;
const IDC_BTN_FONT_DLG: u32 = 1034;
const IDC_BTN_WRAP: u32 = 1035;
const IDC_BTN_ZOOM_100: u32 = 1036;
const IDC_BTN_ZOOM_125: u32 = 1037;
const IDC_BTN_ZOOM_150: u32 = 1038;
const IDC_RIBBON_PASTE: u32 = 1039;
const IDC_RIBBON_CUT: u32 = 1040;
const IDC_RIBBON_COPY: u32 = 1041;
const IDC_BTN_PICTURE: u32 = 1042;
const IDC_BTN_PREVIEW: u32 = 1043;
const IDC_TAB_FILE: u32 = 1050;
const IDC_TAB_HOME: u32 = 1051;
const IDC_TAB_VIEW: u32 = 1052;
const IDC_HELP_BTN: u32 = 1053;
const IDC_COLOR_INK: u32 = 1060;
const IDC_COLOR_BLUE: u32 = 1061;
const IDC_COLOR_ORANGE: u32 = 1062;
const IDC_BTN_RULER: u32 = 1063;
const IDC_BTN_ZOOM_OUT: u32 = 1064;
const IDC_ZOOM_SLIDER: u32 = 1065;
const IDC_BTN_ZOOM_IN: u32 = 1066;

const HOME_CONTROL_IDS: [u32; 22] = [
    IDC_RIBBON_PASTE,
    IDC_RIBBON_CUT,
    IDC_RIBBON_COPY,
    IDC_FONT_COMBO,
    IDC_SIZE_COMBO,
    IDC_BTN_BOLD,
    IDC_BTN_ITALIC,
    IDC_BTN_UNDERLINE,
    IDC_BTN_STRIKE,
    IDC_COLOR_INK,
    IDC_COLOR_BLUE,
    IDC_COLOR_ORANGE,
    IDC_BTN_FONT_DLG,
    IDC_BTN_BULLET,
    IDC_BTN_LEFT,
    IDC_BTN_CENTER,
    IDC_BTN_RIGHT,
    IDC_BTN_DATETIME,
    IDC_BTN_PICTURE,
    IDC_BTN_FIND,
    IDC_BTN_REPLACE,
    IDC_BTN_SELECT_ALL,
];
const VIEW_CONTROL_IDS: [u32; 9] = [
    IDC_BTN_RULER,
    IDC_BTN_WRAP,
    IDC_BTN_ZOOM_OUT,
    IDC_ZOOM_SLIDER,
    IDC_BTN_ZOOM_IN,
    IDC_BTN_ZOOM_100,
    IDC_BTN_ZOOM_125,
    IDC_BTN_ZOOM_150,
    IDC_BTN_PREVIEW,
];

// Classic WordPad ribbon colors.
const COL_RIBBON_BLUE: COLORREF = rgb(38, 108, 178);
const COL_FILE_BG: COLORREF = rgb(24, 82, 142);
const COL_RIBBON_BG: COLORREF = rgb(244, 247, 251);
const COL_RIBBON_BORDER: COLORREF = rgb(150, 175, 200);
const COL_RIBBON_SEP: COLORREF = rgb(206, 218, 232);
const COL_RIBBON_TEXT: COLORREF = rgb(55, 75, 97);
const COL_TAB_ACTIVE_TEXT: COLORREF = rgb(26, 82, 138);
const COL_TAB_INACTIVE_TEXT: COLORREF = rgb(255, 255, 255);
const COL_HELP_BORDER: COLORREF = rgb(30, 85, 140);

// Quick text colors match the website browser toy.
const COL_SWATCH_INK: COLORREF = rgb(31, 41, 55);
const COL_SWATCH_BLUE: COLORREF = rgb(30, 95, 168);
const COL_SWATCH_ORANGE: COLORREF = rgb(217, 87, 29);
const COL_SWATCH_EDGE: COLORREF = rgb(150, 163, 178);
const COL_SWATCH_PRESSED: COLORREF = rgb(215, 230, 247);
const COL_BUTTON_PRESSED: COLORREF = rgb(203, 224, 244);

// Segoe MDL2 Assets glyph codes, present on Windows 10 and 11.
const ICON_PASTE: u16 = 0xE77F;
const ICON_CUT: u16 = 0xE8C6;
const ICON_COPY: u16 = 0xE8C8;
const ICON_PICTURE: u16 = 0xE8B9;
const ICON_DATETIME: u16 = 0xEC92;
const ICON_FONT: u16 = 0xE8D2;
const ICON_BOLD: u16 = 0xE8DD;
const ICON_ITALIC: u16 = 0xE8DB;
const ICON_UNDERLINE: u16 = 0xE8DC;
const ICON_STRIKE: u16 = 0xEDE0;
const ICON_BULLETS: u16 = 0xE8FD;
const ICON_ALIGN_LEFT: u16 = 0xE8E4;
const ICON_ALIGN_CENTER: u16 = 0xE8E3;
const ICON_ALIGN_RIGHT: u16 = 0xE8E2;
const ICON_FIND: u16 = 0xE721;
const ICON_REPLACE: u16 = 0xE8AB;
const ICON_SELECT_ALL: u16 = 0xE8B3;
const ICON_ZOOM_OUT: u16 = 0xE71F;
const ICON_ZOOM_IN: u16 = 0xE8A3;
const ICON_PREVIEW: u16 = 0xE8FF;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Large,
    LargeSmall,
    Compact,
    CompactSmall,
    IconOnly,
    TextOnly,
}

#[derive(Clone, Copy)]
enum ButtonIcon {
    Glyph(u16),
    Ruler,
    WordWrap,
}

fn ribbon_button_spec(id: u32) -> Option<(ButtonKind, ButtonIcon, &'static str)> {
    use ButtonIcon::{Glyph, Ruler, WordWrap};
    use ButtonKind::*;
    let spec = match id {
        IDC_RIBBON_PASTE => (Large, Glyph(ICON_PASTE), "Paste"),
        IDC_RIBBON_CUT => (Compact, Glyph(ICON_CUT), "Cut"),
        IDC_RIBBON_COPY => (Compact, Glyph(ICON_COPY), "Copy"),
        IDC_BTN_BOLD => (IconOnly, Glyph(ICON_BOLD), "Bold"),
        IDC_BTN_ITALIC => (IconOnly, Glyph(ICON_ITALIC), "Italic"),
        IDC_BTN_UNDERLINE => (IconOnly, Glyph(ICON_UNDERLINE), "Underline"),
        IDC_BTN_STRIKE => (IconOnly, Glyph(ICON_STRIKE), "Strikethrough"),
        IDC_BTN_FONT_DLG => (CompactSmall, Glyph(ICON_FONT), "Font..."),
        IDC_BTN_BULLET => (LargeSmall, Glyph(ICON_BULLETS), "Bullets"),
        IDC_BTN_LEFT => (LargeSmall, Glyph(ICON_ALIGN_LEFT), "Left"),
        IDC_BTN_CENTER => (LargeSmall, Glyph(ICON_ALIGN_CENTER), "Center"),
        IDC_BTN_RIGHT => (LargeSmall, Glyph(ICON_ALIGN_RIGHT), "Right"),
        IDC_BTN_PICTURE => (Large, Glyph(ICON_PICTURE), "Picture"),
        IDC_BTN_DATETIME => (Large, Glyph(ICON_DATETIME), "Date and time"),
        IDC_BTN_FIND => (Compact, Glyph(ICON_FIND), "Find"),
        IDC_BTN_REPLACE => (Compact, Glyph(ICON_REPLACE), "Replace"),
        IDC_BTN_SELECT_ALL => (Compact, Glyph(ICON_SELECT_ALL), "Select all"),
        IDC_BTN_RULER => (Compact, Ruler, "Show ruler"),
        IDC_BTN_WRAP => (Compact, WordWrap, "Word Wrap"),
        IDC_BTN_ZOOM_OUT => (IconOnly, Glyph(ICON_ZOOM_OUT), "Zoom out"),
        IDC_BTN_ZOOM_IN => (IconOnly, Glyph(ICON_ZOOM_IN), "Zoom in"),
        IDC_BTN_ZOOM_100 => (TextOnly, Glyph(0), "100%"),
        IDC_BTN_ZOOM_125 => (TextOnly, Glyph(0), "125%"),
        IDC_BTN_ZOOM_150 => (TextOnly, Glyph(0), "150%"),
        IDC_BTN_PREVIEW => (Compact, Glyph(ICON_PREVIEW), "Print Preview"),
        _ => return None,
    };
    Some(spec)
}

// Find/Replace controls.
const ID_FIND_NEXT: u32 = 1;
const ID_FIND_CLOSE: u32 = 2;
const ID_FIND_REPLACE_ONE: u32 = 3003;
const ID_FIND_REPLACE_ALL: u32 = 3004;
const ID_FIND_MATCH_CASE: u32 = 3005;
const ID_FIND_EDIT: u32 = 3006;
const ID_REPLACE_EDIT: u32 = 3007;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DocFormat {
    Rtf,
    Text,
}

struct StreamReader<'a> {
    data: &'a [u8],
    pos: usize,
}

struct StreamWriter {
    data: Vec<u8>,
}

struct App {
    main: HWND,
    edit: HWND,
    status: HWND,
    font_combo: HWND,
    size_combo: HWND,
    zoom_slider: HWND,
    find_hwnd: HWND,
    find_edit: HWND,
    replace_edit: HWND,
    find_case: HWND,
    accel: HACCEL,
    path: Option<PathBuf>,
    format: DocFormat,
    word_wrap: bool,
    show_ruler: bool,
    zoom: u32,
    tab: u8,
    ruler: HWND,
    page_margin: i32,
    recent: Vec<String>,
    updating: bool,
    last_find: Vec<u16>,
    dpi: u32,
    ui_font: HFONT,
    ui_font_bold: HFONT,
    ui_font_small: HFONT,
    icon_font: HFONT,
    icon_font_large: HFONT,
    checks: RefCell<HashMap<u32, bool>>,
    hinst: HINSTANCE,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_slice(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

fn scale_for(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

unsafe fn fill_box(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32, color: COLORREF) {
    if right <= left || bottom <= top {
        return;
    }
    let rc = RECT {
        left,
        top,
        right,
        bottom,
    };
    let brush = CreateSolidBrush(color);
    FillRect(hdc, &rc, brush);
    DeleteObject(brush as HGDIOBJ);
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_label(
    hdc: HDC,
    text: &str,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    color: COLORREF,
    font: HFONT,
) {
    let mut rc = RECT {
        left,
        top,
        right,
        bottom,
    };
    let old_font = SelectObject(hdc, font as HGDIOBJ);
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, color);
    let wtext = wide(text);
    DrawTextW(
        hdc,
        wtext.as_ptr(),
        -1,
        &mut rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(hdc, old_font);
}

fn config_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .map(|dir| dir.join("Padrs"))
}

fn recent_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("recent.txt"))
}

fn load_recent_files() -> Vec<String> {
    let Some(path) = recent_path() else {
        return Vec::new();
    };
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let mut result: Vec<String> = Vec::new();
    for line in lines.iter().rev() {
        result = app_core::normalize_recent_files(&result, line, RECENT_MAX);
    }
    result
}

fn save_recent_files(recent: &[String]) {
    let Some(dir) = config_dir() else {
        return;
    };
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let mut text = String::new();
    for path in recent {
        text.push_str(path);
        text.push('\n');
    }
    let _ = fs::write(dir.join("recent.txt"), text);
}

fn read_window_setting(dir: &Path) -> Option<WindowSetting> {
    let text = fs::read_to_string(dir.join("window.txt")).ok()?;
    app_core::parse_window_setting(&text)
}

unsafe fn load_window_position() -> Option<WindowSetting> {
    let dir = config_dir()?;
    let setting = read_window_setting(&dir).or_else(|| {
        dir.parent()
            .and_then(|base| read_window_setting(&base.join("WordPadRust")))
    })?;
    let rect = RECT {
        left: setting.x,
        top: setting.y,
        right: setting.x.saturating_add(setting.width),
        bottom: setting.y.saturating_add(setting.height),
    };
    let monitor = MonitorFromRect(&rect, MONITOR_DEFAULTTONULL);
    if monitor.is_null() {
        return None;
    }
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(monitor, &mut info) == 0 {
        return None;
    }
    let work = info.rcWork;
    if !app_core::rect_visible_on_work_area(
        setting.x,
        setting.y,
        setting.width,
        setting.height,
        work.left,
        work.top,
        work.right,
        work.bottom,
    ) {
        return None;
    }
    Some(setting)
}

unsafe fn save_window_position(hwnd: HWND) {
    let mut wp: WINDOWPLACEMENT = zeroed();
    wp.length = size_of::<WINDOWPLACEMENT>() as u32;
    if GetWindowPlacement(hwnd, &mut wp) == 0 {
        return;
    }
    let rect = wp.rcNormalPosition;
    let width = (rect.right - rect.left).max(1);
    let height = (rect.bottom - rect.top).max(1);
    let maximized =
        wp.showCmd == SW_SHOWMAXIMIZED as u32 || (wp.flags & WPF_RESTORETOMAXIMIZED) != 0;
    let Some(dir) = config_dir() else {
        return;
    };
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let setting = WindowSetting {
        x: rect.left,
        y: rect.top,
        width,
        height,
        maximized,
    };
    let _ = fs::write(
        dir.join("window.txt"),
        app_core::format_window_setting(&setting),
    );
}

fn windows_dark_mode() -> bool {
    let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let value = wide("AppsUseLightTheme");
    let mut data: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            &mut data as *mut _ as *mut c_void,
            &mut size,
        )
    };
    status == 0 && data == 0
}

unsafe fn apply_title_bar_theme(hwnd: HWND) {
    let dark: i32 = if windows_dark_mode() { 1 } else { 0 };
    let _ = DwmSetWindowAttribute(
        hwnd,
        20,
        &dark as *const i32 as *const c_void,
        size_of::<i32>() as u32,
    );
}

unsafe fn msg_box(hwnd: HWND, text: &str, caption: &str, flags: u32) {
    let t = wide(text);
    let c = wide(caption);
    MessageBoxW(hwnd, t.as_ptr(), c.as_ptr(), flags);
}

unsafe fn delete_font_if_valid(font: HFONT) {
    if !font.is_null() {
        DeleteObject(font as HGDIOBJ);
    }
}

unsafe extern "system" fn set_child_font(hwnd: HWND, lparam: LPARAM) -> i32 {
    SendMessageW(hwnd, WM_SETFONT, lparam as WPARAM, 1);
    1
}

unsafe fn create_font(
    face: &str,
    dpi: u32,
    pt: f32,
    weight: u32,
    italic: bool,
    underline: bool,
    strikeout: bool,
) -> HFONT {
    let height = -((pt * dpi as f32 / 72.0).round() as i32).max(1);
    let f = wide(face);
    CreateFontW(
        height,
        0,
        0,
        0,
        weight as i32,
        italic as u32,
        underline as u32,
        strikeout as u32,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        (DEFAULT_PITCH | FF_DONTCARE) as u32,
        f.as_ptr(),
    )
}

unsafe fn add_item(menu: HMENU, id: u32, text: &str) {
    let w = wide(text);
    AppendMenuW(menu, MF_STRING, id as usize, w.as_ptr());
}

unsafe fn add_sep(menu: HMENU) {
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
}

unsafe fn add_sub(menu: HMENU, label: &str, sub: HMENU) {
    let w = wide(label);
    AppendMenuW(menu, MF_POPUP, sub as usize, w.as_ptr());
}

unsafe fn build_file_menu(app: &App) -> HMENU {
    let menu = CreatePopupMenu();
    add_item(menu, ID_FILE_NEW, "&New\tCtrl+N");
    add_item(menu, ID_FILE_OPEN, "&Open...\tCtrl+O");
    add_item(menu, ID_FILE_SAVE, "&Save\tCtrl+S");
    add_item(menu, ID_FILE_SAVE_AS, "Save &As...\tCtrl+Shift+S");
    add_sep(menu);
    add_item(menu, ID_FILE_PRINT, "&Print...\tCtrl+P");
    add_item(
        menu,
        ID_FILE_PRINT_PREVIEW,
        "Print Pre&view...\tCtrl+Shift+P",
    );
    add_sep(menu);

    let margins = CreatePopupMenu();
    for (i, label) in ["0.5 inch", "0.75 inch", "1 inch", "1.25 inch"]
        .iter()
        .enumerate()
    {
        let id = ID_MARGIN_BASE + i as u32;
        add_item(margins, id, label);
        if app.page_margin == MARGIN_OPTIONS[i] {
            CheckMenuItem(margins, id, MF_BYCOMMAND | MF_CHECKED);
        }
    }
    add_sub(menu, "Page &Margins", margins);

    let recent = CreatePopupMenu();
    if app.recent.is_empty() {
        let w = wide("No recent files");
        AppendMenuW(recent, MF_STRING | MF_GRAYED, 0, w.as_ptr());
    } else {
        for (i, path) in app.recent.iter().enumerate() {
            let label = format!("&{} {}", i + 1, path);
            add_item(recent, ID_RECENT_BASE + i as u32, &label);
        }
        add_sep(recent);
        add_item(recent, ID_RECENT_CLEAR, "&Clear recent files");
    }
    add_sub(menu, "Recent &Files", recent);

    add_sep(menu);
    add_item(menu, ID_HELP_ABOUT, "&About Padrs");
    add_sep(menu);
    add_item(menu, ID_FILE_EXIT, "E&xit");
    menu
}

unsafe fn build_accel() -> HACCEL {
    let mut a: Vec<ACCEL> = Vec::new();
    let mut add = |key: u16, flags: u8, cmd: u32| {
        a.push(ACCEL {
            fVirt: FVIRTKEY | flags,
            key,
            cmd: cmd as u16,
        });
    };
    add(b'N' as u16, FCONTROL, ID_FILE_NEW);
    add(b'O' as u16, FCONTROL, ID_FILE_OPEN);
    add(b'S' as u16, FCONTROL, ID_FILE_SAVE);
    add(b'S' as u16, FCONTROL | FSHIFT, ID_FILE_SAVE_AS);
    add(b'P' as u16, FCONTROL, ID_FILE_PRINT);
    add(b'P' as u16, FCONTROL | FSHIFT, ID_FILE_PRINT_PREVIEW);
    add(b'F' as u16, FALT, ID_TAB_FILE);
    add(b'H' as u16, FALT, ID_TAB_HOME);
    add(b'V' as u16, FALT, ID_TAB_VIEW);
    add(b'F' as u16, FCONTROL, ID_EDIT_FIND);
    add(b'H' as u16, FCONTROL, ID_EDIT_REPLACE);
    add(0x72, 0, ID_EDIT_FIND_NEXT); // F3
    add(b'B' as u16, FCONTROL, ID_CHAR_BOLD);
    add(b'I' as u16, FCONTROL, ID_CHAR_ITALIC);
    add(b'U' as u16, FCONTROL, ID_CHAR_UNDERLINE);
    add(b'L' as u16, FCONTROL, ID_PARA_LEFT);
    add(b'E' as u16, FCONTROL, ID_PARA_CENTER);
    add(b'R' as u16, FCONTROL, ID_PARA_RIGHT);
    add(b'I' as u16, FCONTROL | FSHIFT, ID_INSERT_PICTURE);
    add(0x70, 0, ID_HELP_ABOUT); // F1
    CreateAcceleratorTableW(a.as_ptr(), a.len() as i32)
}

unsafe fn register_classes(hinst: HINSTANCE) {
    #[allow(clippy::manual_dangling_ptr)]
    let app_icon = 1 as *const u16;
    let big = LoadImageW(
        hinst,
        app_icon,
        IMAGE_ICON,
        0,
        0,
        LR_DEFAULTSIZE | LR_DEFAULTCOLOR,
    );
    let small = LoadImageW(
        hinst,
        app_icon,
        IMAGE_ICON,
        GetSystemMetrics(SM_CXSMICON),
        GetSystemMetrics(SM_CYSMICON),
        LR_DEFAULTCOLOR,
    );
    let fallback = LoadIconW(null_mut(), IDI_APPLICATION);
    let icon = if big.is_null() { fallback } else { big };
    let icon_sm = if small.is_null() { icon } else { small };
    let cursor = LoadCursorW(null_mut(), IDC_ARROW);
    let brush = GetSysColorBrush(COLOR_BTNFACE);

    let main_name = wide(MAIN_CLASS);
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(main_wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: icon,
        hCursor: cursor,
        hbrBackground: brush,
        lpszMenuName: null(),
        lpszClassName: main_name.as_ptr(),
        hIconSm: icon_sm,
    };
    RegisterClassExW(&wc);

    let find_name = wide(FIND_CLASS);
    let wc_find = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(find_wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: icon,
        hCursor: cursor,
        hbrBackground: brush,
        lpszMenuName: null(),
        lpszClassName: find_name.as_ptr(),
        hIconSm: icon_sm,
    };
    RegisterClassExW(&wc_find);
    ruler::register_ruler_class(hinst, cursor);
    preview::register_preview_class(hinst, cursor);
}

unsafe extern "system" fn main_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = lparam as *const CREATESTRUCTW;
        if !cs.is_null() {
            let app = (*cs).lpCreateParams as *mut App;
            if !app.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, app as isize);
                (*app).main = hwnd;
            }
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if app.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    if msg == WM_CREATE {
        return (*app).on_create();
    }
    (*app).on_message(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn find_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = lparam as *const CREATESTRUCTW;
        if !cs.is_null() {
            let app = (*cs).lpCreateParams as *mut App;
            if !app.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, app as isize);
            }
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if app.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    match msg {
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as u32;
            match id {
                ID_FIND_NEXT => (*app).find_next_clicked(),
                ID_FIND_CLOSE => (*app).close_find(),
                ID_FIND_REPLACE_ONE => (*app).replace_one(),
                ID_FIND_REPLACE_ALL => (*app).replace_all(),
                _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
            }
            0
        }
        WM_CLOSE => {
            (*app).close_find();
            0
        }
        WM_DESTROY => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn draw_icon_strokes(
    hdc: HDC,
    strokes: &[(i32, i32, i32, i32)],
    width: i32,
    color: COLORREF,
) {
    let pen = CreatePen(PS_SOLID, width.max(1), color);
    let old_pen = SelectObject(hdc, pen as HGDIOBJ);
    for &(x1, y1, x2, y2) in strokes {
        MoveToEx(hdc, x1, y1, null_mut());
        LineTo(hdc, x2, y2);
    }
    SelectObject(hdc, old_pen);
    DeleteObject(pen as HGDIOBJ);
}

unsafe fn draw_ruler_icon(hdc: HDC, left: i32, top: i32, width: i32, height: i32, color: COLORREF) {
    let size = width.min(height).max(1);
    let px = |v: i32| left + (v * size + 8) / 16;
    let py = |v: i32| top + (v * size + 8) / 16;
    let strokes = [
        (px(2), py(5), px(14), py(5)),
        (px(14), py(5), px(14), py(11)),
        (px(14), py(11), px(2), py(11)),
        (px(2), py(11), px(2), py(5)),
        (px(5), py(5), px(5), py(8)),
        (px(8), py(5), px(8), py(9)),
        (px(11), py(5), px(11), py(8)),
    ];
    draw_icon_strokes(hdc, &strokes, (size / 14).max(1), color);
}

unsafe fn draw_word_wrap_icon(
    hdc: HDC,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    color: COLORREF,
) {
    let size = width.min(height).max(1);
    let px = |v: i32| left + (v * size + 8) / 16;
    let py = |v: i32| top + (v * size + 8) / 16;
    let strokes = [
        (px(2), py(3), px(13), py(3)),
        (px(2), py(6), px(13), py(6)),
        (px(2), py(9), px(9), py(9)),
        (px(9), py(9), px(12), py(9)),
        (px(12), py(9), px(12), py(13)),
        (px(12), py(13), px(7), py(13)),
        (px(9), py(11), px(7), py(13)),
        (px(9), py(15), px(7), py(13)),
    ];
    draw_icon_strokes(hdc, &strokes, (size / 14).max(1), color);
}

impl App {
    unsafe fn new(hinst: HINSTANCE) -> App {
        let dpi = GetDpiForSystem().max(96);
        let ui_font = create_font("Segoe UI", dpi, 9.0, FW_NORMAL, false, false, false);
        let ui_font_bold = create_font("Segoe UI", dpi, 9.0, FW_BOLD, false, false, false);
        let ui_font_small = create_font("Segoe UI", dpi, 8.0, FW_NORMAL, false, false, false);
        let icon_font = create_font(
            "Segoe MDL2 Assets",
            dpi,
            12.0,
            FW_NORMAL,
            false,
            false,
            false,
        );
        let icon_font_large = create_font(
            "Segoe MDL2 Assets",
            dpi,
            18.0,
            FW_NORMAL,
            false,
            false,
            false,
        );
        App {
            main: null_mut(),
            edit: null_mut(),
            status: null_mut(),
            font_combo: null_mut(),
            size_combo: null_mut(),
            zoom_slider: null_mut(),
            find_hwnd: null_mut(),
            find_edit: null_mut(),
            replace_edit: null_mut(),
            find_case: null_mut(),
            accel: build_accel(),
            path: None,
            format: DocFormat::Rtf,
            word_wrap: true,
            show_ruler: true,
            zoom: 100,
            tab: 0,
            ruler: null_mut(),
            page_margin: DEFAULT_PAGE_MARGIN,
            recent: load_recent_files(),
            updating: false,
            last_find: Vec::new(),
            dpi,
            ui_font,
            ui_font_bold,
            ui_font_small,
            icon_font,
            icon_font_large,
            checks: RefCell::new(HashMap::new()),
            hinst,
        }
    }

    fn scale(&self, px: i32) -> i32 {
        scale_for(px, self.dpi)
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn child(
        &self,
        parent: HWND,
        class: &str,
        text: &str,
        style: u32,
        exstyle: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        id: u32,
    ) -> HWND {
        let cls = wide(class);
        let txt = wide(text);
        CreateWindowExW(
            exstyle,
            cls.as_ptr(),
            txt.as_ptr(),
            style,
            x,
            y,
            w,
            h,
            parent,
            id as usize as HMENU,
            self.hinst,
            null(),
        )
    }

    unsafe fn set_ui_font(&self, hwnd: HWND) {
        if !hwnd.is_null() {
            SendMessageW(hwnd, WM_SETFONT, self.ui_font as WPARAM, 1);
        }
    }

    unsafe fn on_create(&mut self) -> LRESULT {
        self.build_controls();
        if self.edit.is_null() {
            return -1;
        }
        self.reset_editor();
        self.refresh_all();
        SetFocus(self.edit);
        0
    }

    unsafe fn build_controls(&mut self) {
        let edit_style = WS_CHILD
            | WS_VISIBLE
            | WS_VSCROLL
            | WS_TABSTOP
            | (ES_MULTILINE as u32)
            | (ES_AUTOVSCROLL as u32)
            | (ES_NOHIDESEL as u32);
        let rich_class = wide("RICHEDIT50W");
        self.edit = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            rich_class.as_ptr(),
            null(),
            edit_style,
            0,
            0,
            0,
            0,
            self.main,
            null_mut(),
            self.hinst,
            null(),
        );
        if self.edit.is_null() {
            msg_box(
                self.main,
                "The Windows RichEdit control (Msftedit.dll) could not be created.",
                WINDOW_TITLE,
                MB_OK | MB_ICONERROR,
            );
            return;
        }
        SendMessageW(self.edit, RE_EM_EXLIMITTEXT, 0, 0x7FFF_FFFF);
        SendMessageW(self.edit, RE_EM_SETUNDOLIMIT, 100, 0);
        SendMessageW(
            self.edit,
            RE_EM_SETEVENTMASK,
            0,
            (RE_ENM_CHANGE | RE_ENM_SELCHANGE) as LPARAM,
        );

        let base = WS_CHILD | WS_VISIBLE | WS_TABSTOP;
        let draw_style = base | (BS_OWNERDRAW as u32);
        let hidden_base = WS_CHILD | WS_TABSTOP;
        let hidden_draw = hidden_base | (BS_OWNERDRAW as u32);

        // Real buttons keep the custom-drawn tabs and help button keyboard and
        // screen-reader accessible.
        let tab_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | (BS_OWNERDRAW as u32);
        for (id, text) in [
            (IDC_TAB_FILE, "File"),
            (IDC_TAB_HOME, "Home"),
            (IDC_TAB_VIEW, "View"),
            (IDC_HELP_BTN, "Help"),
        ] {
            self.child(self.main, "BUTTON", text, tab_style, 0, 0, 0, 0, 0, id);
        }
        self.ruler = ruler::create_ruler(self.main, self.hinst, RULER_ID, self.dpi);

        let y_big = self.scale(42);
        let y_row1 = self.scale(44);
        let y_row2 = self.scale(78);
        let y_format = self.scale(76);
        let row_h = self.scale(30);
        let big_h = self.scale(68);
        let format_h = self.scale(28);
        let combo_h = self.scale(260);

        // Clipboard group.
        let paste_btn = self.child(
            self.main,
            "BUTTON",
            "Paste",
            draw_style,
            0,
            self.scale(12),
            y_big,
            self.scale(58),
            big_h,
            IDC_RIBBON_PASTE,
        );
        let cut_btn = self.child(
            self.main,
            "BUTTON",
            "Cut",
            draw_style,
            0,
            self.scale(76),
            y_row1,
            self.scale(72),
            row_h,
            IDC_RIBBON_CUT,
        );
        let copy_btn = self.child(
            self.main,
            "BUTTON",
            "Copy",
            draw_style,
            0,
            self.scale(76),
            y_row2,
            self.scale(72),
            row_h,
            IDC_RIBBON_COPY,
        );

        // Font group.
        self.font_combo = self.child(
            self.main,
            "COMBOBOX",
            "",
            base | WS_VSCROLL | (CBS_DROPDOWNLIST as u32),
            0,
            self.scale(170),
            y_row1,
            self.scale(158),
            combo_h,
            IDC_FONT_COMBO,
        );
        self.size_combo = self.child(
            self.main,
            "COMBOBOX",
            "11",
            base | (CBS_DROPDOWNLIST as u32),
            0,
            self.scale(334),
            y_row1,
            self.scale(54),
            combo_h,
            IDC_SIZE_COMBO,
        );
        SendMessageW(self.size_combo, 0x0141, 6, 0); // CB_LIMITTEXT
        let b_btn = self.child(
            self.main,
            "BUTTON",
            "Bold",
            draw_style,
            0,
            self.scale(170),
            y_format,
            self.scale(28),
            format_h,
            IDC_BTN_BOLD,
        );
        let i_btn = self.child(
            self.main,
            "BUTTON",
            "Italic",
            draw_style,
            0,
            self.scale(200),
            y_format,
            self.scale(28),
            format_h,
            IDC_BTN_ITALIC,
        );
        let u_btn = self.child(
            self.main,
            "BUTTON",
            "Underline",
            draw_style,
            0,
            self.scale(230),
            y_format,
            self.scale(28),
            format_h,
            IDC_BTN_UNDERLINE,
        );
        let s_btn = self.child(
            self.main,
            "BUTTON",
            "Strikethrough",
            draw_style,
            0,
            self.scale(260),
            y_format,
            self.scale(28),
            format_h,
            IDC_BTN_STRIKE,
        );
        let swatch_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | (BS_OWNERDRAW as u32);
        for (id, label, x) in [
            (IDC_COLOR_INK, "Charcoal text", 294),
            (IDC_COLOR_BLUE, "Ribbon blue text", 318),
            (IDC_COLOR_ORANGE, "Padrs orange text", 342),
        ] {
            self.child(
                self.main,
                "BUTTON",
                label,
                swatch_style,
                0,
                self.scale(x),
                y_format,
                self.scale(22),
                format_h,
                id,
            );
        }
        let font_dlg_btn = self.child(
            self.main,
            "BUTTON",
            "Font...",
            draw_style,
            0,
            self.scale(368),
            y_format,
            self.scale(64),
            format_h,
            IDC_BTN_FONT_DLG,
        );

        // Paragraph group.
        let bullet_btn = self.child(
            self.main,
            "BUTTON",
            "Bullets",
            draw_style,
            0,
            self.scale(452),
            y_big,
            self.scale(44),
            big_h,
            IDC_BTN_BULLET,
        );
        let left_btn = self.child(
            self.main,
            "BUTTON",
            "Align left",
            draw_style,
            0,
            self.scale(498),
            y_big,
            self.scale(42),
            big_h,
            IDC_BTN_LEFT,
        );
        let center_btn = self.child(
            self.main,
            "BUTTON",
            "Align center",
            draw_style,
            0,
            self.scale(542),
            y_big,
            self.scale(44),
            big_h,
            IDC_BTN_CENTER,
        );
        let right_btn = self.child(
            self.main,
            "BUTTON",
            "Align right",
            draw_style,
            0,
            self.scale(588),
            y_big,
            self.scale(42),
            big_h,
            IDC_BTN_RIGHT,
        );

        // Insert group.
        let picture_btn = self.child(
            self.main,
            "BUTTON",
            "Picture",
            draw_style,
            0,
            self.scale(650),
            y_big,
            self.scale(74),
            big_h,
            IDC_BTN_PICTURE,
        );
        let datetime_btn = self.child(
            self.main,
            "BUTTON",
            "Date and time",
            draw_style,
            0,
            self.scale(728),
            y_big,
            self.scale(88),
            big_h,
            IDC_BTN_DATETIME,
        );

        // Editing group.
        let find_btn = self.child(
            self.main,
            "BUTTON",
            "Find",
            draw_style,
            0,
            self.scale(836),
            y_row1,
            self.scale(60),
            row_h,
            IDC_BTN_FIND,
        );
        let replace_btn = self.child(
            self.main,
            "BUTTON",
            "Replace",
            draw_style,
            0,
            self.scale(900),
            y_row1,
            self.scale(74),
            row_h,
            IDC_BTN_REPLACE,
        );
        let select_btn = self.child(
            self.main,
            "BUTTON",
            "Select all",
            draw_style,
            0,
            self.scale(836),
            y_row2,
            self.scale(138),
            row_h,
            IDC_BTN_SELECT_ALL,
        );

        // View tab controls (hidden until the View tab is selected).
        let ruler_btn = self.child(
            self.main,
            "BUTTON",
            "Show ruler",
            hidden_draw,
            0,
            self.scale(16),
            self.scale(46),
            self.scale(112),
            self.scale(32),
            IDC_BTN_RULER,
        );
        let wrap_btn = self.child(
            self.main,
            "BUTTON",
            "Word Wrap",
            hidden_draw,
            0,
            self.scale(136),
            self.scale(46),
            self.scale(124),
            self.scale(32),
            IDC_BTN_WRAP,
        );
        let zoom_out_btn = self.child(
            self.main,
            "BUTTON",
            "Zoom out",
            hidden_draw,
            0,
            self.scale(292),
            self.scale(46),
            self.scale(32),
            self.scale(32),
            IDC_BTN_ZOOM_OUT,
        );
        self.zoom_slider = self.child(
            self.main,
            "msctls_trackbar32",
            "Zoom",
            hidden_base | TBS_HORZ | TBS_NOTICKS,
            0,
            self.scale(328),
            self.scale(46),
            self.scale(150),
            self.scale(32),
            IDC_ZOOM_SLIDER,
        );
        SendMessageW(
            self.zoom_slider,
            TBM_SETRANGE,
            1,
            (((200u32) << 16) | 50) as LPARAM,
        );
        SendMessageW(self.zoom_slider, TBM_SETPOS, 1, 100);
        SendMessageW(self.zoom_slider, TBM_SETLINESIZE, 0, 5);
        SendMessageW(self.zoom_slider, TBM_SETPAGESIZE, 0, 10);
        let zoom_in_btn = self.child(
            self.main,
            "BUTTON",
            "Zoom in",
            hidden_draw,
            0,
            self.scale(482),
            self.scale(46),
            self.scale(32),
            self.scale(32),
            IDC_BTN_ZOOM_IN,
        );
        let zoom100_btn = self.child(
            self.main,
            "BUTTON",
            "100%",
            hidden_draw,
            0,
            self.scale(292),
            self.scale(82),
            self.scale(60),
            self.scale(28),
            IDC_BTN_ZOOM_100,
        );
        let zoom125_btn = self.child(
            self.main,
            "BUTTON",
            "125%",
            hidden_draw,
            0,
            self.scale(356),
            self.scale(82),
            self.scale(60),
            self.scale(28),
            IDC_BTN_ZOOM_125,
        );
        let zoom150_btn = self.child(
            self.main,
            "BUTTON",
            "150%",
            hidden_draw,
            0,
            self.scale(420),
            self.scale(82),
            self.scale(60),
            self.scale(28),
            IDC_BTN_ZOOM_150,
        );
        let preview_btn = self.child(
            self.main,
            "BUTTON",
            "Print Preview",
            hidden_draw,
            0,
            self.scale(624),
            self.scale(46),
            self.scale(124),
            self.scale(32),
            IDC_BTN_PREVIEW,
        );
        let _ = (
            paste_btn,
            cut_btn,
            copy_btn,
            b_btn,
            i_btn,
            u_btn,
            s_btn,
            font_dlg_btn,
            bullet_btn,
            left_btn,
            center_btn,
            right_btn,
            picture_btn,
            datetime_btn,
            find_btn,
            replace_btn,
            select_btn,
            ruler_btn,
            wrap_btn,
            zoom_out_btn,
            zoom_in_btn,
            zoom100_btn,
            zoom125_btn,
            zoom150_btn,
            preview_btn,
        );
        for h in [self.font_combo, self.size_combo] {
            self.set_ui_font(h);
        }

        let status_name = wide("msctls_statusbar32");
        self.status = CreateWindowExW(
            0,
            status_name.as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | SBARS_SIZEGRIP,
            0,
            0,
            0,
            0,
            self.main,
            null_mut(),
            self.hinst,
            null(),
        );

        self.populate_combos();
        self.layout();
        DragAcceptFiles(self.main, 1);
    }

    unsafe fn populate_combos(&self) {
        let mut fonts: BTreeSet<String> = BTreeSet::new();
        let hdc = GetDC(self.main);
        if !hdc.is_null() {
            let mut lf: LOGFONTW = zeroed();
            lf.lfCharSet = DEFAULT_CHARSET;
            EnumFontFamiliesExW(
                hdc,
                &lf,
                Some(enum_font_proc),
                &mut fonts as *mut _ as LPARAM,
                0,
            );
            ReleaseDC(self.main, hdc);
        }
        fonts.insert("Calibri".to_string());
        fonts.insert("Segoe UI".to_string());
        for name in &fonts {
            let w = wide(name);
            SendMessageW(self.font_combo, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
        for size in [
            "8", "9", "10", "11", "12", "14", "16", "18", "20", "22", "24", "26", "28", "36", "48",
            "72",
        ] {
            let w = wide(size);
            SendMessageW(self.size_combo, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
        let calibri = wide("Calibri");
        let idx = SendMessageW(
            self.font_combo,
            CB_FINDSTRINGEXACT,
            usize::MAX,
            calibri.as_ptr() as LPARAM,
        );
        if idx >= 0 {
            SendMessageW(self.font_combo, CB_SETCURSEL, idx as WPARAM, 0);
        }
        let eleven = wide("11");
        let idx = SendMessageW(
            self.size_combo,
            CB_FINDSTRINGEXACT,
            usize::MAX,
            eleven.as_ptr() as LPARAM,
        );
        if idx >= 0 {
            SendMessageW(self.size_combo, CB_SETCURSEL, idx as WPARAM, 0);
        }
    }

    unsafe fn layout(&self) {
        if self.main.is_null() || self.edit.is_null() {
            return;
        }
        let mut rc: RECT = zeroed();
        GetClientRect(self.main, &mut rc);
        let w = rc.right.max(0);
        let client_h = rc.bottom.max(0);
        let ribbon_h = self.ribbon_height();
        let ruler_h = if self.show_ruler { self.scale(26) } else { 0 };
        let status_h = self.scale(26);
        let edit_h = (client_h - ribbon_h - ruler_h - status_h).max(0);
        if !self.ruler.is_null() {
            ShowWindow(self.ruler, if self.show_ruler { SW_SHOW } else { SW_HIDE });
            MoveWindow(self.ruler, 0, ribbon_h, w, ruler_h, 1);
        }
        MoveWindow(self.edit, 0, ribbon_h + ruler_h, w, edit_h, 1);

        let th = self.tab_strip_h();
        for (id, left, width) in [
            (IDC_TAB_FILE, 6, 62),
            (IDC_TAB_HOME, 72, 76),
            (IDC_TAB_VIEW, 152, 74),
        ] {
            let h = GetDlgItem(self.main, id as i32);
            if !h.is_null() {
                MoveWindow(
                    h,
                    self.scale(left),
                    self.scale(4),
                    self.scale(width),
                    th - self.scale(4),
                    1,
                );
            }
        }
        let help = GetDlgItem(self.main, IDC_HELP_BTN as i32);
        if !help.is_null() {
            let hs = self.scale(24);
            MoveWindow(help, (w - self.scale(38)).max(0), self.scale(5), hs, hs, 1);
        }

        if !self.status.is_null() {
            SendMessageW(self.status, WM_SIZE, 0, 0);
            let parts = [w * 24 / 100, w * 46 / 100, w * 70 / 100, -1];
            SendMessageW(self.status, SB_SETPARTS, 4, parts.as_ptr() as LPARAM);
        }
        self.refresh_status();
    }

    fn ribbon_height(&self) -> i32 {
        self.scale(142)
    }

    fn tab_strip_h(&self) -> i32 {
        self.scale(34)
    }

    unsafe fn show_file_menu(&self) {
        let menu = build_file_menu(self);
        let mut pt = POINT {
            x: self.scale(8),
            y: self.tab_strip_h(),
        };
        ClientToScreen(self.main, &mut pt);
        let cmd = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            self.main,
            null(),
        );
        DestroyMenu(menu);
        if cmd != 0 {
            PostMessageW(self.main, WM_COMMAND, cmd as WPARAM, 0);
        }
        SetFocus(self.edit);
    }

    unsafe fn set_tab(&mut self, tab: u8) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        for id in HOME_CONTROL_IDS {
            let h = GetDlgItem(self.main, id as i32);
            if !h.is_null() {
                ShowWindow(h, if tab == 0 { SW_SHOW } else { SW_HIDE });
            }
        }
        for id in VIEW_CONTROL_IDS {
            let h = GetDlgItem(self.main, id as i32);
            if !h.is_null() {
                ShowWindow(h, if tab == 1 { SW_SHOW } else { SW_HIDE });
            }
        }
        for id in [IDC_TAB_FILE, IDC_TAB_HOME, IDC_TAB_VIEW] {
            let h = GetDlgItem(self.main, id as i32);
            if !h.is_null() {
                InvalidateRect(h, null(), 0);
            }
        }
        self.invalidate_ribbon();
    }

    unsafe fn invalidate_ribbon(&self) {
        let mut rc: RECT = zeroed();
        GetClientRect(self.main, &mut rc);
        rc.bottom = self.ribbon_height();
        InvalidateRect(self.main, &rc, 0);
    }

    unsafe fn sync_ruler(&self) {
        if self.ruler.is_null() {
            return;
        }
        let pf = self.get_para_format();
        let metrics = RulerMetrics {
            margin_left: self.page_margin,
            page_width: PAGE_WIDTH_TWIPS,
            left_indent: pf.dxStartIndent.max(0),
            first_line_indent: pf.dxOffset,
            right_indent: pf.dxRightIndent.max(0),
        };
        ruler::set_metrics(self.ruler, metrics);
    }

    unsafe fn apply_ruler_metrics(&mut self) {
        if self.ruler.is_null() {
            return;
        }
        let metrics = ruler::get_metrics(self.ruler);
        let mut pf: PARAFORMAT2 = zeroed();
        pf.cbSize = size_of::<PARAFORMAT2>() as u32;
        pf.dwMask = RE_PFM_STARTINDENT | RE_PFM_OFFSET | RE_PFM_RIGHTINDENT;
        pf.dxStartIndent = metrics.left_indent;
        pf.dxOffset = metrics.first_line_indent;
        pf.dxRightIndent = metrics.right_indent;
        SendMessageW(self.edit, RE_EM_SETPARAFORMAT, 0, &pf as *const _ as LPARAM);
        self.after_doc_action();
    }

    unsafe fn paint_tab_button(&self, dis: &DRAWITEMSTRUCT) {
        let hdc = dis.hDC;
        let rc = dis.rcItem;
        let id = dis.CtlID;
        if id == IDC_HELP_BTN {
            fill_box(hdc, rc.left, rc.top, rc.right, rc.bottom, COL_RIBBON_BLUE);
            let r = ((rc.right - rc.left).min(rc.bottom - rc.top) / 2 - self.scale(2)).max(4);
            let cx = (rc.left + rc.right) / 2;
            let cy = (rc.top + rc.bottom) / 2;
            let pressed = dis.itemState & ODS_SELECTED != 0;
            let fill = if pressed {
                rgb(224, 232, 240)
            } else {
                COL_TAB_INACTIVE_TEXT
            };
            let brush = CreateSolidBrush(fill);
            let pen = CreatePen(PS_SOLID, 1, COL_HELP_BORDER);
            let old_brush = SelectObject(hdc, brush as HGDIOBJ);
            let old_pen = SelectObject(hdc, pen as HGDIOBJ);
            Ellipse(hdc, cx - r, cy - r, cx + r + 1, cy + r + 1);
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            DeleteObject(brush as HGDIOBJ);
            DeleteObject(pen as HGDIOBJ);
            draw_label(
                hdc,
                "?",
                cx - r,
                cy - r,
                cx + r + 1,
                cy + r + 1,
                COL_TAB_ACTIVE_TEXT,
                self.ui_font_bold,
            );
        } else {
            let active =
                (id == IDC_TAB_HOME && self.tab == 0) || (id == IDC_TAB_VIEW && self.tab == 1);
            let bg = if id == IDC_TAB_FILE {
                COL_FILE_BG
            } else if active {
                COL_RIBBON_BG
            } else {
                COL_RIBBON_BLUE
            };
            fill_box(hdc, rc.left, rc.top, rc.right, rc.bottom, bg);
            if dis.itemState & ODS_SELECTED != 0 && id != IDC_TAB_FILE && !active {
                fill_box(hdc, rc.left, rc.top, rc.right, rc.bottom, rgb(28, 92, 154));
            }
            let text = match id {
                IDC_TAB_FILE => "File",
                IDC_TAB_HOME => "Home",
                _ => "View",
            };
            let color = if active {
                COL_TAB_ACTIVE_TEXT
            } else {
                COL_TAB_INACTIVE_TEXT
            };
            draw_label(
                hdc,
                text,
                rc.left,
                rc.top,
                rc.right,
                rc.bottom,
                color,
                self.ui_font_bold,
            );
        }
        if dis.itemState & ODS_FOCUS != 0 {
            let mut focus = rc;
            focus.left += self.scale(3);
            focus.right -= self.scale(3);
            focus.top += self.scale(3);
            focus.bottom -= self.scale(3);
            DrawFocusRect(hdc, &focus);
        }
    }

    unsafe fn paint_color_button(&self, dis: &DRAWITEMSTRUCT) {
        let hdc = dis.hDC;
        let rc = dis.rcItem;
        let color = match dis.CtlID {
            IDC_COLOR_INK => COL_SWATCH_INK,
            IDC_COLOR_BLUE => COL_SWATCH_BLUE,
            IDC_COLOR_ORANGE => COL_SWATCH_ORANGE,
            _ => return,
        };
        let pressed = dis.itemState & ODS_SELECTED != 0;
        fill_box(
            hdc,
            rc.left,
            rc.top,
            rc.right,
            rc.bottom,
            if pressed {
                COL_SWATCH_PRESSED
            } else {
                COL_RIBBON_BG
            },
        );
        let cx = (rc.left + rc.right) / 2;
        let cy = (rc.top + rc.bottom) / 2;
        let outer = self.scale(9).max(7);

        let white = CreateSolidBrush(rgb(255, 255, 255));
        let edge_pen = CreatePen(
            PS_SOLID,
            1,
            if pressed {
                COL_RIBBON_BLUE
            } else {
                COL_SWATCH_EDGE
            },
        );
        let old_brush = SelectObject(hdc, white as HGDIOBJ);
        let old_pen = SelectObject(hdc, edge_pen as HGDIOBJ);
        Ellipse(hdc, cx - outer, cy - outer, cx + outer + 1, cy + outer + 1);

        let fill = CreateSolidBrush(color);
        let fill_pen = CreatePen(PS_SOLID, 1, color);
        SelectObject(hdc, fill as HGDIOBJ);
        SelectObject(hdc, fill_pen as HGDIOBJ);
        let inner = (outer - self.scale(2).max(1)).max(4);
        Ellipse(hdc, cx - inner, cy - inner, cx + inner + 1, cy + inner + 1);

        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        DeleteObject(white as HGDIOBJ);
        DeleteObject(edge_pen as HGDIOBJ);
        DeleteObject(fill as HGDIOBJ);
        DeleteObject(fill_pen as HGDIOBJ);

        if dis.itemState & ODS_FOCUS != 0 {
            let mut focus = rc;
            focus.left += self.scale(1);
            focus.right -= self.scale(1);
            focus.top += self.scale(1);
            focus.bottom -= self.scale(1);
            DrawFocusRect(hdc, &focus);
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_button_icon(
        &self,
        hdc: HDC,
        icon: ButtonIcon,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        color: COLORREF,
        large: bool,
    ) {
        match icon {
            ButtonIcon::Glyph(code) => {
                let text = char::from_u32(code as u32)
                    .map(|c| c.to_string())
                    .unwrap_or_default();
                draw_label(
                    hdc,
                    &text,
                    left,
                    top,
                    right,
                    bottom,
                    color,
                    if large {
                        self.icon_font_large
                    } else {
                        self.icon_font
                    },
                );
            }
            ButtonIcon::Ruler => draw_ruler_icon(hdc, left, top, right - left, bottom - top, color),
            ButtonIcon::WordWrap => {
                draw_word_wrap_icon(hdc, left, top, right - left, bottom - top, color)
            }
        }
    }

    unsafe fn paint_ribbon_button(
        &self,
        dis: &DRAWITEMSTRUCT,
        kind: ButtonKind,
        icon: ButtonIcon,
        label: &str,
    ) {
        let hdc = dis.hDC;
        let rc = dis.rcItem;
        let pressed = dis.itemState & ODS_SELECTED != 0;
        let checked = self
            .checks
            .borrow()
            .get(&dis.CtlID)
            .copied()
            .unwrap_or(false);
        fill_box(
            hdc,
            rc.left,
            rc.top,
            rc.right,
            rc.bottom,
            if pressed {
                COL_BUTTON_PRESSED
            } else if checked {
                COL_SWATCH_PRESSED
            } else {
                COL_RIBBON_BG
            },
        );
        if pressed || checked {
            let t = self.scale(1).max(1);
            fill_box(hdc, rc.left, rc.top, rc.right, rc.top + t, COL_RIBBON_BLUE);
            fill_box(
                hdc,
                rc.left,
                rc.bottom - t,
                rc.right,
                rc.bottom,
                COL_RIBBON_BLUE,
            );
            fill_box(
                hdc,
                rc.left,
                rc.top,
                rc.left + t,
                rc.bottom,
                COL_RIBBON_BLUE,
            );
            fill_box(
                hdc,
                rc.right - t,
                rc.top,
                rc.right,
                rc.bottom,
                COL_RIBBON_BLUE,
            );
        }
        let color = if pressed {
            COL_TAB_ACTIVE_TEXT
        } else {
            COL_RIBBON_TEXT
        };
        match kind {
            ButtonKind::Large | ButtonKind::LargeSmall => {
                let box_size = self.scale(26);
                let icon_top = rc.top + self.scale(7);
                let icon_left = (rc.left + rc.right - box_size) / 2;
                self.paint_button_icon(
                    hdc,
                    icon,
                    icon_left,
                    icon_top,
                    icon_left + box_size,
                    icon_top + box_size,
                    color,
                    true,
                );
                let (font, label_top) = if kind == ButtonKind::LargeSmall {
                    (self.ui_font_small, rc.top + self.scale(39))
                } else {
                    (self.ui_font, rc.top + self.scale(38))
                };
                draw_label(
                    hdc,
                    label,
                    rc.left + self.scale(2),
                    label_top,
                    rc.right - self.scale(2),
                    rc.bottom - self.scale(4),
                    color,
                    font,
                );
            }
            ButtonKind::Compact => {
                let box_size = self.scale(16);
                let icon_left = rc.left + self.scale(6);
                let icon_top = rc.top + (rc.bottom - rc.top - box_size) / 2;
                self.paint_button_icon(
                    hdc,
                    icon,
                    icon_left,
                    icon_top,
                    icon_left + box_size,
                    icon_top + box_size,
                    color,
                    false,
                );
                draw_label(
                    hdc,
                    label,
                    icon_left + box_size + self.scale(4),
                    rc.top,
                    rc.right - self.scale(4),
                    rc.bottom,
                    color,
                    self.ui_font,
                );
            }
            ButtonKind::CompactSmall => {
                let box_size = self.scale(14);
                let icon_left = rc.left + self.scale(5);
                let icon_top = rc.top + (rc.bottom - rc.top - box_size) / 2;
                self.paint_button_icon(
                    hdc,
                    icon,
                    icon_left,
                    icon_top,
                    icon_left + box_size,
                    icon_top + box_size,
                    color,
                    false,
                );
                draw_label(
                    hdc,
                    label,
                    icon_left + box_size + self.scale(3),
                    rc.top,
                    rc.right - self.scale(2),
                    rc.bottom,
                    color,
                    self.ui_font_small,
                );
            }
            ButtonKind::IconOnly => {
                self.paint_button_icon(
                    hdc, icon, rc.left, rc.top, rc.right, rc.bottom, color, false,
                );
            }
            ButtonKind::TextOnly => {
                draw_label(
                    hdc,
                    label,
                    rc.left + self.scale(2),
                    rc.top,
                    rc.right - self.scale(2),
                    rc.bottom,
                    color,
                    self.ui_font,
                );
            }
        }
        if dis.itemState & ODS_FOCUS != 0 {
            let inset = if matches!(kind, ButtonKind::Large | ButtonKind::LargeSmall) {
                self.scale(3)
            } else {
                self.scale(2)
            };
            let mut focus = rc;
            focus.left += inset;
            focus.right -= inset;
            focus.top += inset;
            focus.bottom -= inset;
            DrawFocusRect(hdc, &focus);
        }
    }

    unsafe fn paint_ribbon(&self, hwnd: HWND) {
        let mut ps: PAINTSTRUCT = zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        if hdc.is_null() {
            return;
        }
        let mut rc: RECT = zeroed();
        GetClientRect(hwnd, &mut rc);
        let w = rc.right;
        let th = self.tab_strip_h();
        let rh = self.ribbon_height();

        fill_box(hdc, 0, 0, w, th, COL_RIBBON_BLUE);
        fill_box(hdc, 0, th, w, rh, COL_RIBBON_BG);
        fill_box(hdc, 0, rh - self.scale(1), w, rh, COL_RIBBON_BORDER);

        if self.tab == 0 {
            for x in [160, 444, 638, 824] {
                let sx = self.scale(x);
                fill_box(
                    hdc,
                    sx,
                    th + self.scale(8),
                    sx + self.scale(1),
                    rh - self.scale(6),
                    COL_RIBBON_SEP,
                );
            }
            for (label, l, r) in [
                ("Clipboard", 8, 156),
                ("Font", 164, 438),
                ("Paragraph", 446, 634),
                ("Insert", 640, 820),
                ("Editing", 826, 980),
            ] {
                draw_label(
                    hdc,
                    label,
                    self.scale(l),
                    rh - self.scale(20),
                    self.scale(r),
                    rh - self.scale(4),
                    COL_RIBBON_TEXT,
                    self.ui_font_small,
                );
            }
        } else {
            for x in [282, 612] {
                let sx = self.scale(x);
                fill_box(
                    hdc,
                    sx,
                    th + self.scale(8),
                    sx + self.scale(1),
                    rh - self.scale(6),
                    COL_RIBBON_SEP,
                );
            }
            for (label, l, r) in [
                ("Show or hide", 8, 276),
                ("Zoom", 288, 604),
                ("Page", 616, 744),
            ] {
                draw_label(
                    hdc,
                    label,
                    self.scale(l),
                    rh - self.scale(20),
                    self.scale(r),
                    rh - self.scale(4),
                    COL_RIBBON_TEXT,
                    self.ui_font_small,
                );
            }
            let zoom_text = format!("{}%", self.zoom);
            draw_label(
                hdc,
                &zoom_text,
                self.scale(518),
                self.scale(46),
                self.scale(590),
                self.scale(78),
                COL_RIBBON_TEXT,
                self.ui_font_bold,
            );
        }

        EndPaint(hwnd, &ps);
    }

    unsafe fn default_char_format() -> CHARFORMAT2W {
        let mut cf: CHARFORMAT2W = zeroed();
        cf.cbSize = size_of::<CHARFORMAT2W>() as u32;
        cf.dwMask = RE_CFM_FACE
            | RE_CFM_SIZE
            | RE_CFM_BOLD
            | RE_CFM_ITALIC
            | RE_CFM_UNDERLINE
            | RE_CFM_STRIKEOUT
            | RE_CFM_COLOR
            | RE_CFM_CHARSET
            | RE_CFM_WEIGHT;
        cf.dwEffects = 0;
        cf.yHeight = 220;
        cf.crTextColor = 0;
        cf.bCharSet = DEFAULT_CHARSET;
        cf.wWeight = FW_NORMAL as u16;
        for (i, ch) in "Calibri".encode_utf16().take(31).enumerate() {
            cf.szFaceName[i] = ch;
        }
        cf
    }

    unsafe fn reset_editor(&mut self) {
        let empty = wide("");
        SetWindowTextW(self.edit, empty.as_ptr());

        let cf = Self::default_char_format();
        SendMessageW(
            self.edit,
            RE_EM_SETCHARFORMAT,
            RE_SCF_DEFAULT,
            &cf as *const _ as LPARAM,
        );

        let mut pf: PARAFORMAT2 = zeroed();
        pf.cbSize = size_of::<PARAFORMAT2>() as u32;
        pf.dwMask = RE_PFM_ALIGNMENT | RE_PFM_NUMBERING;
        pf.wAlignment = RE_PFA_LEFT;
        pf.wNumbering = 0;
        SendMessageW(
            self.edit,
            RE_EM_SETPARAFORMAT,
            RE_SPF_SETDEFAULT,
            &pf as *const _ as LPARAM,
        );

        SendMessageW(self.edit, RE_EM_EMPTYUNDOBUFFER, 0, 0);
        SendMessageW(self.edit, RE_EM_SETMODIFY, 0, 0);
        SendMessageW(self.edit, RE_EM_SETSEL, 0, 0);
        SendMessageW(self.edit, RE_EM_SETZOOM, 1, 1);
        self.zoom = 100;
    }

    unsafe fn get_char_format(&self) -> CHARFORMAT2W {
        let mut cf: CHARFORMAT2W = zeroed();
        cf.cbSize = size_of::<CHARFORMAT2W>() as u32;
        SendMessageW(
            self.edit,
            RE_EM_GETCHARFORMAT,
            RE_SCF_SELECTION,
            &mut cf as *mut _ as LPARAM,
        );
        cf
    }

    unsafe fn get_para_format(&self) -> PARAFORMAT2 {
        let mut pf: PARAFORMAT2 = zeroed();
        pf.cbSize = size_of::<PARAFORMAT2>() as u32;
        SendMessageW(
            self.edit,
            RE_EM_GETPARAFORMAT,
            0,
            &mut pf as *mut _ as LPARAM,
        );
        pf
    }

    unsafe fn document_word_count(&self) -> usize {
        if self.edit.is_null() {
            return 0;
        }
        let len = SendMessageW(self.edit, WM_GETTEXTLENGTH, 0, 0) as usize;
        if len == 0 {
            return 0;
        }
        let mut buf = vec![0u16; len + 1];
        let copied =
            SendMessageW(self.edit, WM_GETTEXT, buf.len(), buf.as_mut_ptr() as LPARAM) as usize;
        let text = String::from_utf16_lossy(&buf[..copied.min(len)]);
        app_core::count_words(&text)
    }

    fn is_modified(&self) -> bool {
        unsafe { SendMessageW(self.edit, RE_EM_GETMODIFY, 0, 0) != 0 }
    }

    fn display_name(&self) -> String {
        match &self.path {
            Some(p) => p
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Untitled".to_string()),
            None => "Untitled".to_string(),
        }
    }

    unsafe fn refresh_title(&self) {
        if self.main.is_null() {
            return;
        }
        let name = self.display_name();
        let mark = if self.is_modified() { "*" } else { "" };
        let title = format!("{}{} - {}", mark, name, WINDOW_TITLE);
        SetWindowTextW(self.main, wide(&title).as_ptr());
    }

    unsafe fn refresh_status(&self) {
        if self.status.is_null() || self.edit.is_null() {
            return;
        }
        let mut sel: CHARRANGE = zeroed();
        SendMessageW(self.edit, RE_EM_EXGETSEL, 0, &mut sel as *mut _ as LPARAM);
        let line_idx = SendMessageW(self.edit, RE_EM_EXLINEFROMCHAR, 0, sel.cpMin as LPARAM) as i32;
        let line_start =
            SendMessageW(self.edit, RE_EM_LINEINDEX, line_idx.max(0) as WPARAM, 0) as i32;
        let part0 = app_core::format_line_col(line_idx.max(0) as usize, line_start, sel.cpMin);
        let part1 = format!("Words: {}", self.document_word_count());
        let part2 = format!("{}%", self.zoom);
        let part3 = if self.is_modified() {
            "Modified".to_string()
        } else if self.path.is_some() {
            "Saved".to_string()
        } else {
            "Ready".to_string()
        };
        for (i, text) in [part0, part1, part2, part3].iter().enumerate() {
            let w = wide(text);
            SendMessageW(self.status, SB_SETTEXTW, i, w.as_ptr() as LPARAM);
        }
    }

    unsafe fn refresh_toolbar(&self) {
        if self.edit.is_null() {
            return;
        }
        let cf = self.get_char_format();
        let faces = self.font_combo;
        let sizes = self.size_combo;
        let _ = (faces, sizes);

        let face = wide_slice(&cf.szFaceName);
        let wface = wide(&face);
        let idx = SendMessageW(
            self.font_combo,
            CB_FINDSTRINGEXACT,
            usize::MAX,
            wface.as_ptr() as LPARAM,
        );
        if idx >= 0 {
            SendMessageW(self.font_combo, CB_SETCURSEL, idx as WPARAM, 0);
        }
        let pts = if cf.yHeight > 0 {
            cf.yHeight as f32 / 20.0
        } else {
            11.0
        };
        let size_text = if (pts - pts.round()).abs() < 0.05 {
            format!("{}", pts.round() as i32)
        } else {
            format!("{:.1}", pts)
        };
        let wsize = wide(&size_text);
        let mut size_idx = SendMessageW(
            self.size_combo,
            CB_FINDSTRINGEXACT,
            usize::MAX,
            wsize.as_ptr() as LPARAM,
        );
        if size_idx < 0 {
            size_idx = SendMessageW(self.size_combo, CB_ADDSTRING, 0, wsize.as_ptr() as LPARAM);
        }
        if size_idx >= 0 {
            SendMessageW(self.size_combo, CB_SETCURSEL, size_idx as WPARAM, 0);
        }

        self.set_check(IDC_BTN_BOLD, cf.dwEffects & RE_CFE_BOLD != 0);
        self.set_check(IDC_BTN_ITALIC, cf.dwEffects & RE_CFE_ITALIC != 0);
        self.set_check(IDC_BTN_UNDERLINE, cf.dwEffects & RE_CFE_UNDERLINE != 0);
        self.set_check(IDC_BTN_STRIKE, cf.dwEffects & RE_CFE_STRIKEOUT != 0);

        let pf = self.get_para_format();
        self.set_check(IDC_BTN_LEFT, pf.wAlignment == RE_PFA_LEFT);
        self.set_check(IDC_BTN_CENTER, pf.wAlignment == RE_PFA_CENTER);
        self.set_check(IDC_BTN_RIGHT, pf.wAlignment == RE_PFA_RIGHT);
        self.set_check(IDC_BTN_BULLET, pf.wNumbering == RE_PFN_BULLET);
        self.sync_ruler();
    }

    unsafe fn set_check(&self, id: u32, checked: bool) {
        self.checks.borrow_mut().insert(id, checked);
        let h = GetDlgItem(self.main, id as i32);
        if !h.is_null() {
            let state = if checked { BST_CHECKED } else { BST_UNCHECKED } as usize;
            SendMessageW(h, BM_SETCHECK, state, 0);
            InvalidateRect(h, null(), 0);
        }
    }

    unsafe fn sync_view_checks(&self) {
        self.set_check(IDC_BTN_RULER, self.show_ruler);
        self.set_check(IDC_BTN_WRAP, self.word_wrap);
        self.set_check(IDC_BTN_ZOOM_100, self.zoom == 100);
        self.set_check(IDC_BTN_ZOOM_125, self.zoom == 125);
        self.set_check(IDC_BTN_ZOOM_150, self.zoom == 150);
        if !self.zoom_slider.is_null() {
            SendMessageW(self.zoom_slider, TBM_SETPOS, 1, self.zoom as LPARAM);
        }
        self.invalidate_ribbon();
    }

    unsafe fn refresh_all(&self) {
        self.refresh_title();
        self.refresh_toolbar();
        self.refresh_status();
        self.sync_view_checks();
    }

    unsafe fn after_doc_action(&self) {
        SetFocus(self.edit);
        self.refresh_title();
        self.refresh_toolbar();
        self.refresh_status();
    }

    unsafe fn insert_picture(&mut self) {
        match image::insert_picture_dialog(self.main, self.edit, self.hinst) {
            Ok(()) => self.after_doc_action(),
            Err(err) => {
                msg_box(
                    self.main,
                    &format!("Could not insert the picture:\n{}", err),
                    WINDOW_TITLE,
                    MB_OK | MB_ICONERROR,
                );
                SetFocus(self.edit);
            }
        }
    }

    unsafe fn remember_recent(&mut self, path: &Path) {
        let value = path.to_string_lossy().to_string();
        if value.is_empty() {
            return;
        }
        let updated = app_core::normalize_recent_files(&self.recent, &value, RECENT_MAX);
        self.recent = updated;
        save_recent_files(&self.recent);
    }

    unsafe fn open_recent(&mut self, path: &str) {
        let file = PathBuf::from(path);
        if !file.is_file() {
            self.recent
                .retain(|entry| !entry.eq_ignore_ascii_case(path));
            save_recent_files(&self.recent);
            msg_box(
                self.main,
                &format!("The file could not be found:\n{}", path),
                WINDOW_TITLE,
                MB_OK | MB_ICONWARNING,
            );
            return;
        }
        if !self.confirm_unsaved() {
            return;
        }
        if let Err(err) = self.load_path(&file) {
            msg_box(
                self.main,
                &format!("Could not open the file:\n{}", err),
                WINDOW_TITLE,
                MB_OK | MB_ICONERROR,
            );
        }
        SetFocus(self.edit);
    }

    unsafe fn release_fonts(&mut self) {
        for font in [
            self.ui_font,
            self.ui_font_bold,
            self.ui_font_small,
            self.icon_font,
            self.icon_font_large,
        ] {
            delete_font_if_valid(font);
        }
        self.ui_font = null_mut();
        self.ui_font_bold = null_mut();
        self.ui_font_small = null_mut();
        self.icon_font = null_mut();
        self.icon_font_large = null_mut();
    }

    unsafe fn apply_dpi(&mut self, dpi: u32) {
        if dpi == self.dpi || dpi < 96 {
            return;
        }
        let new_ui_font = create_font("Segoe UI", dpi, 9.0, FW_NORMAL, false, false, false);
        let new_ui_font_bold = create_font("Segoe UI", dpi, 9.0, FW_BOLD, false, false, false);
        let new_ui_font_small = create_font("Segoe UI", dpi, 8.0, FW_NORMAL, false, false, false);
        let new_icon_font = create_font(
            "Segoe MDL2 Assets",
            dpi,
            12.0,
            FW_NORMAL,
            false,
            false,
            false,
        );
        let new_icon_font_large = create_font(
            "Segoe MDL2 Assets",
            dpi,
            18.0,
            FW_NORMAL,
            false,
            false,
            false,
        );
        if [
            new_ui_font,
            new_ui_font_bold,
            new_ui_font_small,
            new_icon_font,
            new_icon_font_large,
        ]
        .iter()
        .any(|font| font.is_null())
        {
            for font in [
                new_ui_font,
                new_ui_font_bold,
                new_ui_font_small,
                new_icon_font,
                new_icon_font_large,
            ] {
                delete_font_if_valid(font);
            }
            return;
        }

        let old_ui_font = self.ui_font;
        let old_ui_font_bold = self.ui_font_bold;
        let old_ui_font_small = self.ui_font_small;
        let old_icon_font = self.icon_font;
        let old_icon_font_large = self.icon_font_large;

        self.dpi = dpi;
        self.ui_font = new_ui_font;
        self.ui_font_bold = new_ui_font_bold;
        self.ui_font_small = new_ui_font_small;
        self.icon_font = new_icon_font;
        self.icon_font_large = new_icon_font_large;
        self.reposition_controls();
        for id in [
            IDC_RIBBON_PASTE,
            IDC_RIBBON_CUT,
            IDC_RIBBON_COPY,
            IDC_FONT_COMBO,
            IDC_SIZE_COMBO,
            IDC_BTN_BOLD,
            IDC_BTN_ITALIC,
            IDC_BTN_UNDERLINE,
            IDC_BTN_STRIKE,
            IDC_BTN_FONT_DLG,
            IDC_BTN_BULLET,
            IDC_BTN_LEFT,
            IDC_BTN_CENTER,
            IDC_BTN_RIGHT,
            IDC_BTN_PICTURE,
            IDC_BTN_DATETIME,
            IDC_BTN_FIND,
            IDC_BTN_REPLACE,
            IDC_BTN_SELECT_ALL,
            IDC_BTN_RULER,
            IDC_BTN_WRAP,
            IDC_BTN_ZOOM_OUT,
            IDC_BTN_ZOOM_IN,
            IDC_BTN_ZOOM_100,
            IDC_BTN_ZOOM_125,
            IDC_BTN_ZOOM_150,
            IDC_BTN_PREVIEW,
        ] {
            let h = GetDlgItem(self.main, id as i32);
            self.set_ui_font(h);
        }
        if !self.find_hwnd.is_null() && IsWindow(self.find_hwnd) != 0 {
            EnumChildWindows(self.find_hwnd, Some(set_child_font), self.ui_font as LPARAM);
        }
        for font in [
            old_ui_font,
            old_ui_font_bold,
            old_ui_font_small,
            old_icon_font,
            old_icon_font_large,
        ] {
            delete_font_if_valid(font);
        }
        if !self.ruler.is_null() {
            ruler::set_dpi(self.ruler, dpi);
        }
        self.layout();
        InvalidateRect(self.main, null(), 0);
    }

    unsafe fn reposition_controls(&self) {
        let place = |id: u32, x: i32, y: i32, w: i32, h: i32| {
            let hwnd = GetDlgItem(self.main, id as i32);
            if !hwnd.is_null() {
                MoveWindow(
                    hwnd,
                    self.scale(x),
                    self.scale(y),
                    self.scale(w),
                    self.scale(h),
                    1,
                );
            }
        };
        place(IDC_RIBBON_PASTE, 12, 42, 58, 68);
        place(IDC_RIBBON_CUT, 76, 44, 72, 30);
        place(IDC_RIBBON_COPY, 76, 78, 72, 30);
        place(IDC_FONT_COMBO, 170, 44, 158, 260);
        place(IDC_SIZE_COMBO, 334, 44, 54, 260);
        place(IDC_BTN_BOLD, 170, 76, 28, 28);
        place(IDC_BTN_ITALIC, 200, 76, 28, 28);
        place(IDC_BTN_UNDERLINE, 230, 76, 28, 28);
        place(IDC_BTN_STRIKE, 260, 76, 28, 28);
        place(IDC_COLOR_INK, 294, 76, 22, 28);
        place(IDC_COLOR_BLUE, 318, 76, 22, 28);
        place(IDC_COLOR_ORANGE, 342, 76, 22, 28);
        place(IDC_BTN_FONT_DLG, 368, 76, 64, 28);
        place(IDC_BTN_BULLET, 452, 42, 44, 68);
        place(IDC_BTN_LEFT, 498, 42, 42, 68);
        place(IDC_BTN_CENTER, 542, 42, 44, 68);
        place(IDC_BTN_RIGHT, 588, 42, 42, 68);
        place(IDC_BTN_PICTURE, 650, 42, 74, 68);
        place(IDC_BTN_DATETIME, 728, 42, 88, 68);
        place(IDC_BTN_FIND, 836, 44, 60, 30);
        place(IDC_BTN_REPLACE, 900, 44, 74, 30);
        place(IDC_BTN_SELECT_ALL, 836, 78, 138, 30);
        place(IDC_BTN_RULER, 16, 46, 112, 32);
        place(IDC_BTN_WRAP, 136, 46, 124, 32);
        place(IDC_BTN_ZOOM_OUT, 292, 46, 32, 32);
        place(IDC_ZOOM_SLIDER, 328, 46, 150, 32);
        place(IDC_BTN_ZOOM_IN, 482, 46, 32, 32);
        place(IDC_BTN_ZOOM_100, 292, 82, 60, 28);
        place(IDC_BTN_ZOOM_125, 356, 82, 60, 28);
        place(IDC_BTN_ZOOM_150, 420, 82, 60, 28);
        place(IDC_BTN_PREVIEW, 624, 46, 124, 32);
        for (id, left, width) in [
            (IDC_TAB_FILE, 6, 62),
            (IDC_TAB_HOME, 72, 76),
            (IDC_TAB_VIEW, 152, 74),
        ] {
            place(id, left, 4, width, 30);
        }
    }

    unsafe fn on_message(
        &mut self,
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if self.edit.is_null() && msg != WM_DESTROY {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        match msg {
            WM_COMMAND => {
                self.on_command(wparam, lparam);
                0
            }
            WM_NOTIFY => {
                let nm = lparam as *const NMHDR;
                if !nm.is_null() && (*nm).hwndFrom == self.edit && (*nm).code == RE_EN_SELCHANGE {
                    self.refresh_toolbar();
                    self.refresh_status();
                }
                0
            }
            WM_SIZE => {
                self.layout();
                0
            }
            WM_HSCROLL if !self.zoom_slider.is_null() && lparam as HWND == self.zoom_slider => {
                // Trackbar scroll codes: 0..3 line/page, 4..5 thumb, 6..7 ends.
                let code = (wparam & 0xFFFF) as u32;
                let tracked = ((wparam >> 16) & 0xFFFF) as u32;
                let pos = match code {
                    4 | 5 => tracked,
                    0 => self.zoom.saturating_sub(5),
                    1 => self.zoom.saturating_add(5),
                    2 => self.zoom.saturating_sub(10),
                    3 => self.zoom.saturating_add(10),
                    6 => 50,
                    7 => 200,
                    _ => self.zoom,
                };
                self.apply_zoom(pos);
                0
            }
            WM_PAINT => {
                self.paint_ribbon(hwnd);
                0
            }
            WM_DRAWITEM => {
                let dis = lparam as *const DRAWITEMSTRUCT;
                if !dis.is_null() {
                    let id = (*dis).CtlID;
                    if matches!(
                        id,
                        IDC_TAB_FILE | IDC_TAB_HOME | IDC_TAB_VIEW | IDC_HELP_BTN
                    ) {
                        self.paint_tab_button(&*dis);
                        return 1;
                    }
                    if matches!(id, IDC_COLOR_INK | IDC_COLOR_BLUE | IDC_COLOR_ORANGE) {
                        self.paint_color_button(&*dis);
                        return 1;
                    }
                    if let Some((kind, icon, label)) = ribbon_button_spec(id) {
                        self.paint_ribbon_button(&*dis, kind, icon, label);
                        return 1;
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_DPICHANGED => {
                let new_dpi = (((wparam >> 16) & 0xFFFF) as u32).max(96);
                self.apply_dpi(new_dpi);
                let suggested = lparam as *const RECT;
                if !suggested.is_null() {
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        (*suggested).left,
                        (*suggested).top,
                        (*suggested).right - (*suggested).left,
                        (*suggested).bottom - (*suggested).top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                self.layout();
                0
            }
            WM_SETFOCUS => {
                if !self.edit.is_null() {
                    SetFocus(self.edit);
                }
                0
            }
            WM_CLOSE => {
                if self.confirm_unsaved() {
                    save_window_position(self.main);
                    DestroyWindow(self.main);
                }
                0
            }
            WM_DESTROY => {
                self.release_fonts();
                PostQuitMessage(0);
                0
            }
            WM_DROPFILES => {
                self.on_dropfiles(wparam);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe fn on_command(&mut self, wparam: WPARAM, lparam: LPARAM) {
        let id = (wparam & 0xFFFF) as u32;
        let code = ((wparam >> 16) & 0xFFFF) as u32;
        let ctrl = lparam as HWND;

        if ctrl == self.edit {
            if code == RE_EN_CHANGE {
                self.refresh_title();
                self.refresh_status();
            } else if code == RE_EN_SELCHANGE {
                self.refresh_toolbar();
                self.refresh_status();
            }
            return;
        }
        if ctrl == self.font_combo && code == CBN_SELENDOK {
            if !self.updating {
                self.apply_font_combo();
                SetFocus(self.edit);
            }
            return;
        }
        if ctrl == self.size_combo {
            if matches!(code, CBN_SELENDOK | CBN_KILLFOCUS) && !self.updating {
                self.apply_size_combo();
                if code == CBN_SELENDOK {
                    SetFocus(self.edit);
                }
            }
            return;
        }
        if ctrl == self.ruler && code == RULER_CHANGED {
            self.apply_ruler_metrics();
            return;
        }

        match id {
            ID_FILE_NEW | IDC_TOOL_NEW => self.new_document(),
            ID_FILE_OPEN | IDC_TOOL_OPEN => self.open_document_ui(),
            ID_FILE_SAVE | IDC_TOOL_SAVE => {
                self.save_document(false);
            }
            ID_FILE_SAVE_AS => {
                self.save_document(true);
            }
            ID_FILE_PRINT => self.print_document(),
            ID_FILE_PRINT_PREVIEW | IDC_BTN_PREVIEW => {
                preview::show_preview(
                    self.main,
                    self.edit,
                    self.hinst,
                    self.dpi,
                    ID_FILE_PRINT,
                    self.page_margin,
                );
            }
            ID_FILE_EXIT => {
                PostMessageW(self.main, WM_CLOSE, 0, 0);
            }
            IDC_TAB_FILE | ID_TAB_FILE => self.show_file_menu(),
            IDC_TAB_HOME | ID_TAB_HOME => {
                self.set_tab(0);
                SetFocus(self.edit);
            }
            IDC_TAB_VIEW | ID_TAB_VIEW => {
                self.set_tab(1);
                SetFocus(self.edit);
            }
            IDC_HELP_BTN => {
                self.show_about();
                SetFocus(self.edit);
            }
            ID_RECENT_CLEAR => {
                self.recent.clear();
                save_recent_files(&self.recent);
            }
            ID_EDIT_UNDO => {
                SendMessageW(self.edit, RE_EM_UNDO, 0, 0);
                self.after_doc_action();
            }
            ID_EDIT_REDO => {
                SendMessageW(self.edit, RE_EM_REDO, 0, 0);
                self.after_doc_action();
            }
            ID_EDIT_CUT | IDC_RIBBON_CUT => {
                SendMessageW(self.edit, WM_CUT, 0, 0);
                self.after_doc_action();
            }
            ID_EDIT_COPY | IDC_RIBBON_COPY => {
                SendMessageW(self.edit, WM_COPY, 0, 0);
                self.after_doc_action();
            }
            ID_EDIT_PASTE | IDC_RIBBON_PASTE => {
                SendMessageW(self.edit, WM_PASTE, 0, 0);
                self.after_doc_action();
            }
            ID_EDIT_CLEAR => {
                SendMessageW(self.edit, WM_CLEAR, 0, 0);
                self.after_doc_action();
            }
            ID_EDIT_SELECT_ALL | IDC_BTN_SELECT_ALL => {
                SendMessageW(self.edit, RE_EM_SETSEL, 0, -1);
                SetFocus(self.edit);
                self.refresh_toolbar();
                self.refresh_status();
            }
            ID_EDIT_FIND | IDC_BTN_FIND => self.show_find_window(false),
            ID_EDIT_REPLACE | IDC_BTN_REPLACE => self.show_find_window(true),
            ID_EDIT_FIND_NEXT => self.find_next_with_last(),
            ID_VIEW_WORD_WRAP | IDC_BTN_WRAP => self.toggle_word_wrap(),
            IDC_BTN_RULER => self.toggle_ruler(),
            IDC_BTN_ZOOM_OUT => self.set_zoom(self.zoom.saturating_sub(10).max(50)),
            IDC_BTN_ZOOM_IN => self.set_zoom(self.zoom.saturating_add(10).min(200)),
            ID_VIEW_ZOOM_100 | IDC_BTN_ZOOM_100 => self.set_zoom(100),
            ID_VIEW_ZOOM_125 | IDC_BTN_ZOOM_125 => self.set_zoom(125),
            ID_VIEW_ZOOM_150 | IDC_BTN_ZOOM_150 => self.set_zoom(150),
            ID_INSERT_DATETIME | IDC_BTN_DATETIME => self.insert_datetime(),
            ID_INSERT_PICTURE | IDC_BTN_PICTURE => self.insert_picture(),
            ID_FORMAT_FONT | IDC_BTN_FONT_DLG => self.font_dialog(),
            IDC_COLOR_INK | IDC_COLOR_BLUE | IDC_COLOR_ORANGE => {
                let color = match id {
                    IDC_COLOR_INK => COL_SWATCH_INK,
                    IDC_COLOR_BLUE => COL_SWATCH_BLUE,
                    _ => COL_SWATCH_ORANGE,
                };
                self.apply_text_color(color);
            }
            ID_CHAR_BOLD | IDC_BTN_BOLD => self.toggle_char_effect(RE_CFM_BOLD, RE_CFE_BOLD),
            ID_CHAR_ITALIC | IDC_BTN_ITALIC => {
                self.toggle_char_effect(RE_CFM_ITALIC, RE_CFE_ITALIC)
            }
            ID_CHAR_UNDERLINE | IDC_BTN_UNDERLINE => {
                self.toggle_char_effect(RE_CFM_UNDERLINE, RE_CFE_UNDERLINE)
            }
            ID_CHAR_STRIKE | IDC_BTN_STRIKE => {
                self.toggle_char_effect(RE_CFM_STRIKEOUT, RE_CFE_STRIKEOUT)
            }
            ID_PARA_LEFT | IDC_BTN_LEFT => self.set_alignment(RE_PFA_LEFT),
            ID_PARA_CENTER | IDC_BTN_CENTER => self.set_alignment(RE_PFA_CENTER),
            ID_PARA_RIGHT | IDC_BTN_RIGHT => self.set_alignment(RE_PFA_RIGHT),
            ID_INSERT_BULLET | IDC_BTN_BULLET => self.toggle_bullets(),
            ID_HELP_ABOUT => self.show_about(),
            id if (ID_RECENT_BASE..ID_RECENT_BASE + RECENT_MAX as u32).contains(&id) => {
                let index = (id - ID_RECENT_BASE) as usize;
                if let Some(path) = self.recent.get(index).cloned() {
                    self.open_recent(&path);
                }
            }
            id if (ID_MARGIN_BASE..ID_MARGIN_BASE + MARGIN_OPTIONS.len() as u32).contains(&id) => {
                self.page_margin = MARGIN_OPTIONS[(id - ID_MARGIN_BASE) as usize];
                self.sync_ruler();
            }
            _ => {}
        }
    }

    unsafe fn apply_font_combo(&mut self) {
        let idx = SendMessageW(self.font_combo, CB_GETCURSEL, 0, 0);
        if idx < 0 {
            return;
        }
        let mut buf = [0u16; 64];
        let len = SendMessageW(
            self.font_combo,
            CB_GETLBTEXT,
            idx as WPARAM,
            buf.as_mut_ptr() as LPARAM,
        )
        .max(0) as usize;
        if len == 0 {
            return;
        }
        let mut cf: CHARFORMAT2W = zeroed();
        cf.cbSize = size_of::<CHARFORMAT2W>() as u32;
        cf.dwMask = RE_CFM_FACE;
        for i in 0..31 {
            if i < len {
                cf.szFaceName[i] = buf[i];
            }
        }
        let old = self.updating;
        self.updating = true;
        SendMessageW(
            self.edit,
            RE_EM_SETCHARFORMAT,
            RE_SCF_SELECTION,
            &cf as *const _ as LPARAM,
        );
        self.updating = old;
        self.refresh_toolbar();
    }

    unsafe fn apply_size_combo(&mut self) {
        let mut buf = [0u16; 32];
        let len = GetWindowTextW(self.size_combo, buf.as_mut_ptr(), 32).max(0) as usize;
        if len == 0 {
            self.refresh_toolbar();
            return;
        }
        let raw = String::from_utf16_lossy(&buf[..len]);
        let raw = raw.trim().trim_end_matches("pt").trim();
        let Ok(pt) = raw.parse::<f32>() else {
            self.refresh_toolbar();
            return;
        };
        let pt = pt.clamp(4.0, 400.0);
        let mut cf: CHARFORMAT2W = zeroed();
        cf.cbSize = size_of::<CHARFORMAT2W>() as u32;
        cf.dwMask = RE_CFM_SIZE;
        cf.yHeight = (pt * 20.0).round() as i32;
        let old = self.updating;
        self.updating = true;
        SendMessageW(
            self.edit,
            RE_EM_SETCHARFORMAT,
            RE_SCF_SELECTION,
            &cf as *const _ as LPARAM,
        );
        self.updating = old;
        self.refresh_toolbar();
    }

    unsafe fn toggle_char_effect(&mut self, mask: u32, effect: u32) {
        let cur = self.get_char_format();
        let on = cur.dwEffects & effect != 0;
        let mut cf: CHARFORMAT2W = zeroed();
        cf.cbSize = size_of::<CHARFORMAT2W>() as u32;
        cf.dwMask = mask;
        cf.dwEffects = if on { 0 } else { effect };
        SendMessageW(
            self.edit,
            RE_EM_SETCHARFORMAT,
            RE_SCF_SELECTION,
            &cf as *const _ as LPARAM,
        );
        self.after_doc_action();
    }

    unsafe fn set_alignment(&mut self, align: u16) {
        let mut pf: PARAFORMAT2 = zeroed();
        pf.cbSize = size_of::<PARAFORMAT2>() as u32;
        pf.dwMask = RE_PFM_ALIGNMENT;
        pf.wAlignment = align;
        SendMessageW(self.edit, RE_EM_SETPARAFORMAT, 0, &pf as *const _ as LPARAM);
        self.after_doc_action();
    }

    unsafe fn toggle_bullets(&mut self) {
        let cur = self.get_para_format();
        let mut pf: PARAFORMAT2 = zeroed();
        pf.cbSize = size_of::<PARAFORMAT2>() as u32;
        pf.dwMask = RE_PFM_NUMBERING;
        pf.wNumbering = if cur.wNumbering == RE_PFN_BULLET {
            0
        } else {
            RE_PFN_BULLET
        };
        SendMessageW(self.edit, RE_EM_SETPARAFORMAT, 0, &pf as *const _ as LPARAM);
        self.after_doc_action();
    }

    unsafe fn toggle_word_wrap(&mut self) {
        self.word_wrap = !self.word_wrap;
        // RichEdit ignores runtime ES_AUTOHSCROLL changes; target width 0 wraps
        // to the window, while width 1 disables wrapping.
        let width = if self.word_wrap { 0 } else { 1 };
        SendMessageW(self.edit, RE_EM_SETTARGETDEVICE, 0, width);
        ShowScrollBar(self.edit, SB_HORZ, if self.word_wrap { 0 } else { 1 });
        self.sync_view_checks();
        SetFocus(self.edit);
    }

    unsafe fn apply_zoom(&mut self, zoom: u32) {
        let zoom = zoom.clamp(50, 200);
        let g = gcd(zoom, 100);
        SendMessageW(
            self.edit,
            RE_EM_SETZOOM,
            (zoom / g) as WPARAM,
            (100 / g) as LPARAM,
        );
        self.zoom = zoom;
        self.refresh_status();
        self.sync_view_checks();
    }

    unsafe fn set_zoom(&mut self, zoom: u32) {
        self.apply_zoom(zoom);
        SetFocus(self.edit);
    }

    unsafe fn toggle_ruler(&mut self) {
        self.show_ruler = !self.show_ruler;
        self.layout();
        self.sync_view_checks();
        SetFocus(self.edit);
    }

    unsafe fn insert_datetime(&mut self) {
        let mut st: SYSTEMTIME = zeroed();
        GetLocalTime(&mut st);
        let months = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let month = months
            .get((st.wMonth as usize).saturating_sub(1))
            .copied()
            .unwrap_or("");
        let hour24 = st.wHour % 24;
        let hour = match hour24 % 12 {
            0 => 12,
            h => h,
        };
        let ampm = if hour24 < 12 { "AM" } else { "PM" };
        let text = format!(
            "{} {}, {} {}:{:02} {}",
            month, st.wDay, st.wYear, hour, st.wMinute, ampm
        );
        let w = wide(&text);
        SendMessageW(self.edit, RE_EM_REPLACESEL, 1, w.as_ptr() as LPARAM);
        self.after_doc_action();
    }

    unsafe fn font_dialog(&mut self) {
        let cur = self.get_char_format();
        let pts = if cur.yHeight > 0 {
            cur.yHeight as f32 / 20.0
        } else {
            11.0
        };
        let mut lf: LOGFONTW = zeroed();
        lf.lfHeight = -(((pts * self.dpi as f32 / 72.0).round()) as i32).max(1);
        lf.lfWeight = if cur.dwEffects & RE_CFE_BOLD != 0 {
            FW_BOLD as i32
        } else if cur.wWeight > 0 {
            cur.wWeight as i32
        } else {
            FW_NORMAL as i32
        };
        lf.lfItalic = if cur.dwEffects & RE_CFE_ITALIC != 0 {
            1
        } else {
            0
        };
        lf.lfUnderline = if cur.dwEffects & RE_CFE_UNDERLINE != 0 {
            1
        } else {
            0
        };
        lf.lfStrikeOut = if cur.dwEffects & RE_CFE_STRIKEOUT != 0 {
            1
        } else {
            0
        };
        lf.lfCharSet = if cur.bCharSet != 0 {
            cur.bCharSet
        } else {
            DEFAULT_CHARSET
        };
        lf.lfFaceName.copy_from_slice(&cur.szFaceName);

        let hdc = GetDC(self.main);
        let mut cfd: CHOOSEFONTW = zeroed();
        cfd.lStructSize = size_of::<CHOOSEFONTW>() as u32;
        cfd.hwndOwner = self.main;
        cfd.hDC = hdc;
        cfd.lpLogFont = &mut lf;
        cfd.iPointSize = (pts * 10.0).round() as i32;
        cfd.Flags = CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT | CF_EFFECTS | CF_NOVERTFONTS;
        cfd.rgbColors = if cur.dwEffects & RE_CFE_AUTOCOLOR != 0 {
            0
        } else {
            cur.crTextColor
        };
        cfd.nSizeMin = 4;
        cfd.nSizeMax = 400;

        let ok = ChooseFontW(&mut cfd) != 0;
        if ok {
            let mut cf: CHARFORMAT2W = zeroed();
            cf.cbSize = size_of::<CHARFORMAT2W>() as u32;
            cf.dwMask = RE_CFM_FACE
                | RE_CFM_SIZE
                | RE_CFM_BOLD
                | RE_CFM_ITALIC
                | RE_CFM_UNDERLINE
                | RE_CFM_STRIKEOUT
                | RE_CFM_COLOR
                | RE_CFM_CHARSET
                | RE_CFM_WEIGHT;
            cf.dwEffects = 0;
            if lf.lfWeight >= 600 {
                cf.dwEffects |= RE_CFE_BOLD;
            }
            if lf.lfItalic != 0 {
                cf.dwEffects |= RE_CFE_ITALIC;
            }
            if lf.lfUnderline != 0 {
                cf.dwEffects |= RE_CFE_UNDERLINE;
            }
            if lf.lfStrikeOut != 0 {
                cf.dwEffects |= RE_CFE_STRIKEOUT;
            }
            cf.yHeight = if cfd.iPointSize > 0 {
                cfd.iPointSize * 2
            } else {
                ((pts * 20.0).round() as i32).max(80)
            };
            cf.crTextColor = cfd.rgbColors;
            cf.bCharSet = lf.lfCharSet;
            cf.wWeight = lf.lfWeight.clamp(0, u16::MAX as i32) as u16;
            cf.szFaceName.copy_from_slice(&lf.lfFaceName);
            SendMessageW(
                self.edit,
                RE_EM_SETCHARFORMAT,
                RE_SCF_SELECTION,
                &cf as *const _ as LPARAM,
            );
        }
        ReleaseDC(self.main, hdc);
        if ok {
            self.after_doc_action();
        }
    }

    unsafe fn apply_text_color(&mut self, color: COLORREF) {
        let mut cf: CHARFORMAT2W = zeroed();
        cf.cbSize = size_of::<CHARFORMAT2W>() as u32;
        cf.dwMask = RE_CFM_COLOR;
        cf.crTextColor = color;
        SendMessageW(
            self.edit,
            RE_EM_SETCHARFORMAT,
            RE_SCF_SELECTION,
            &cf as *const _ as LPARAM,
        );
        self.after_doc_action();
    }

    unsafe fn show_about(&self) {
        let text = "Padrs\n\nA crisp, crate-friendly native Windows rich text editor built with Rust and the Windows RichEdit control.\n\nInspired by the classic Microsoft WordPad sample (MIT License).\nSupports RTF and plain text files, character and paragraph formatting, pictures, an interactive ruler with page margins, print preview, recent files, find and replace, and printing.";
        msg_box(self.main, text, "About Padrs", MB_OK | MB_ICONINFORMATION);
    }

    unsafe fn confirm_unsaved(&mut self) -> bool {
        if !self.is_modified() {
            return true;
        }
        let text = format!("Do you want to save changes to {}?", self.display_name());
        let r = MessageBoxW(
            self.main,
            wide(&text).as_ptr(),
            wide(WINDOW_TITLE).as_ptr(),
            MB_YESNOCANCEL | MB_ICONWARNING,
        );
        if r == IDYES {
            self.save_document(false)
        } else {
            r == IDNO
        }
    }

    unsafe fn new_document(&mut self) {
        if !self.confirm_unsaved() {
            return;
        }
        self.reset_editor();
        self.path = None;
        self.format = DocFormat::Rtf;
        self.refresh_all();
        SetFocus(self.edit);
    }

    unsafe fn open_document_ui(&mut self) {
        if !self.confirm_unsaved() {
            return;
        }
        if let Some(path) = self.choose_open_path() {
            if let Err(err) = self.load_path(&path) {
                msg_box(
                    self.main,
                    &format!("Could not open the file:\n{}", err),
                    WINDOW_TITLE,
                    MB_OK | MB_ICONERROR,
                );
            }
        }
        SetFocus(self.edit);
    }

    unsafe fn choose_open_path(&self) -> Option<PathBuf> {
        let mut file_buf = vec![0u16; 32768];
        let filter = filter_string(&[
            ("Rich Text Format (*.rtf)", "*.rtf"),
            ("Text Documents (*.txt)", "*.txt"),
            ("All Files (*.*)", "*.*"),
        ]);
        let title = wide("Open");
        let initial_dir = self
            .path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|p| wide(&p.to_string_lossy()));

        let mut ofn: OPENFILENAMEW = zeroed();
        ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = self.main;
        ofn.hInstance = self.hinst;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = if self.format == DocFormat::Rtf { 1 } else { 2 };
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        if let Some(dir) = &initial_dir {
            ofn.lpstrInitialDir = dir.as_ptr();
        }
        ofn.Flags = OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_HIDEREADONLY
            | OFN_NOCHANGEDIR;
        if GetOpenFileNameW(&mut ofn) == 0 {
            return None;
        }
        let path = wide_slice(&file_buf);
        if path.is_empty() {
            None
        } else {
            Some(PathBuf::from(path))
        }
    }

    unsafe fn choose_save_path(
        &self,
        suggested_name: &str,
        format: DocFormat,
    ) -> Option<(PathBuf, DocFormat)> {
        let mut file_buf = vec![0u16; 32768];
        let name = wide(suggested_name);
        let n = name.len().min(file_buf.len());
        file_buf[..n].copy_from_slice(&name[..n]);

        let filter = filter_string(&[
            ("Rich Text Format (*.rtf)", "*.rtf"),
            ("Text Documents (*.txt)", "*.txt"),
            ("All Files (*.*)", "*.*"),
        ]);
        let title = wide("Save As");

        let mut ofn: OPENFILENAMEW = zeroed();
        ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = self.main;
        ofn.hInstance = self.hinst;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = if format == DocFormat::Rtf { 1 } else { 2 };
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = OFN_EXPLORER
            | OFN_OVERWRITEPROMPT
            | OFN_HIDEREADONLY
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST;
        if GetSaveFileNameW(&mut ofn) == 0 {
            return None;
        }
        let raw = wide_slice(&file_buf);
        if raw.is_empty() {
            return None;
        }
        let mut path = PathBuf::from(raw);
        let ext_empty = path.extension().map(|e| e.is_empty()).unwrap_or(true);
        let chosen_ext = if ofn.nFilterIndex == 2 { "txt" } else { "rtf" };
        if ext_empty {
            path.set_extension(chosen_ext);
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let fmt = if ext.is_empty() {
            if ofn.nFilterIndex == 1 {
                DocFormat::Rtf
            } else {
                DocFormat::Text
            }
        } else if DocKind::for_path(&path.to_string_lossy()) == DocKind::Text {
            DocFormat::Text
        } else if ext == "rtf" || ofn.nFilterIndex == 1 {
            DocFormat::Rtf
        } else {
            DocFormat::Text
        };
        Some((path, fmt))
    }

    unsafe fn save_document(&mut self, save_as: bool) -> bool {
        let path;
        let mut format = self.format;
        if save_as || self.path.is_none() {
            let ext = if self.format == DocFormat::Rtf {
                "rtf"
            } else {
                "txt"
            };
            let suggested = match &self.path {
                Some(p) => p
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| format!("Untitled.{}", ext)),
                None => format!("Untitled.{}", ext),
            };
            match self.choose_save_path(&suggested, self.format) {
                Some((p, f)) => {
                    path = p;
                    format = f;
                }
                None => return false,
            }
        } else {
            path = self.path.clone().unwrap_or_default();
        }

        let result = match format {
            DocFormat::Rtf => save_rtf(self.edit, &path),
            DocFormat::Text => save_text(self.edit, &path),
        };
        match result {
            Ok(()) => {
                self.remember_recent(&path);
                self.path = Some(path);
                self.format = format;
                SendMessageW(self.edit, RE_EM_SETMODIFY, 0, 0);
                self.refresh_title();
                self.refresh_status();
                true
            }
            Err(err) => {
                msg_box(
                    self.main,
                    &format!("Could not save the file:\n{}", err),
                    WINDOW_TITLE,
                    MB_OK | MB_ICONERROR,
                );
                false
            }
        }
    }

    unsafe fn load_path(&mut self, path: &Path) -> Result<(), String> {
        let data = fs::read(path).map_err(|e| e.to_string())?;
        let is_rtf = DocKind::for_open(&path.to_string_lossy(), &data).is_rtf();

        if is_rtf {
            if !data.starts_with(b"{\\rtf") {
                return Err("The file is not valid Rich Text Format.".to_string());
            }
            self.reset_editor();
            let mut reader = StreamReader {
                data: &data,
                pos: 0,
            };
            let mut es = EDITSTREAM {
                dwCookie: &mut reader as *mut _ as usize,
                dwError: 0,
                pfnCallback: Some(stream_in_callback),
            };
            let read = SendMessageW(
                self.edit,
                RE_EM_STREAMIN,
                RE_SF_RTF as WPARAM,
                &mut es as *mut _ as LPARAM,
            );
            if es.dwError != 0 || read <= 0 {
                return Err("RichEdit could not read the RTF content.".to_string());
            }
        } else {
            let text = decode_text(&data);
            self.reset_editor();
            let normalized = text
                .replace("\r\n", "\n")
                .replace('\r', "\n")
                .replace('\n', "\r\n");
            SetWindowTextW(self.edit, wide(&normalized).as_ptr());
        }

        SendMessageW(self.edit, RE_EM_EMPTYUNDOBUFFER, 0, 0);
        SendMessageW(self.edit, RE_EM_SETMODIFY, 0, 0);
        SendMessageW(self.edit, RE_EM_SETSEL, 0, 0);
        self.path = Some(path.to_path_buf());
        self.format = if is_rtf {
            DocFormat::Rtf
        } else {
            DocFormat::Text
        };
        self.remember_recent(path);
        self.refresh_all();
        Ok(())
    }

    unsafe fn on_dropfiles(&mut self, wparam: WPARAM) {
        let hdrop = wparam as HDROP;
        let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, null_mut(), 0);
        if count == 0 {
            DragFinish(hdrop);
            return;
        }
        let len = DragQueryFileW(hdrop, 0, null_mut(), 0);
        let mut buf = vec![0u16; len as usize + 1];
        DragQueryFileW(hdrop, 0, buf.as_mut_ptr(), len + 1);
        DragFinish(hdrop);
        if !self.confirm_unsaved() {
            return;
        }
        let path = PathBuf::from(wide_slice(&buf));
        if let Err(err) = self.load_path(&path) {
            msg_box(
                self.main,
                &format!("Could not open the file:\n{}", err),
                WINDOW_TITLE,
                MB_OK | MB_ICONERROR,
            );
        }
        SetFocus(self.edit);
    }

    unsafe fn print_document(&mut self) {
        let mut pd: PRINTDLGW = zeroed();
        pd.lStructSize = size_of::<PRINTDLGW>() as u32;
        pd.hwndOwner = self.main;
        pd.hInstance = self.hinst;
        pd.Flags =
            PD_RETURNDC | PD_NOPAGENUMS | PD_NOSELECTION | PD_NOCURRENTPAGE | PD_HIDEPRINTTOFILE;
        pd.nCopies = 1;
        if PrintDlgW(&mut pd) == 0 {
            return;
        }
        let hdc = pd.hDC;
        if hdc.is_null() {
            return;
        }

        let dpi_x = GetDeviceCaps(hdc, LOGPIXELSX as i32).max(1);
        let dpi_y = GetDeviceCaps(hdc, LOGPIXELSY as i32).max(1);
        let page_w = GetDeviceCaps(hdc, HORZRES as i32) * 1440 / dpi_x;
        let page_h = GetDeviceCaps(hdc, VERTRES as i32) * 1440 / dpi_y;
        let max_margin = ((page_w.min(page_h) - 360) / 2).max(0);
        let margin = self.page_margin.clamp(0, max_margin);

        let doc_name = wide(&self.display_name());
        let doc = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: doc_name.as_ptr(),
            lpszOutput: null(),
            lpszDatatype: null(),
            fwType: 0,
        };
        let copies = pd.nCopies.max(1);
        let text_len = GetWindowTextLengthW(self.edit);
        let mut failed = false;
        let mut pages_printed = 0u32;

        for _ in 0..copies {
            if StartDocW(hdc, &doc) <= 0 {
                failed = true;
                break;
            }
            let mut cp_min = 0i32;
            let mut pages = 0u32;
            loop {
                let _ = StartPage(hdc);
                let mut fr: FORMATRANGE = zeroed();
                fr.hdc = hdc;
                fr.hdcTarget = hdc;
                fr.rc = RECT {
                    left: margin,
                    top: margin,
                    right: (page_w - margin).max(margin + 1),
                    bottom: (page_h - margin).max(margin + 1),
                };
                fr.rcPage = RECT {
                    left: 0,
                    top: 0,
                    right: page_w.max(1),
                    bottom: page_h.max(1),
                };
                fr.chrg.cpMin = cp_min;
                fr.chrg.cpMax = -1;
                let next =
                    SendMessageW(self.edit, RE_EM_FORMATRANGE, 1, &mut fr as *mut _ as LPARAM)
                        as i32;
                let _ = EndPage(hdc);
                pages += 1;
                if next <= 0 || next <= cp_min || next >= text_len || pages > 500 {
                    break;
                }
                cp_min = next;
            }
            SendMessageW(self.edit, RE_EM_FORMATRANGE, 0, 0);
            let _ = EndDoc(hdc);
            pages_printed += pages;
            if pages == 0 || pages > 500 {
                failed = true;
                break;
            }
        }
        let _ = DeleteDC(hdc);
        if failed {
            msg_box(
                self.main,
                "The document could not be printed.",
                WINDOW_TITLE,
                MB_OK | MB_ICONERROR,
            );
        } else if pages_printed == 0 {
            msg_box(
                self.main,
                "There was nothing to print.",
                WINDOW_TITLE,
                MB_OK,
            );
        }
        SetFocus(self.edit);
    }

    // ---------- Find and Replace ----------

    unsafe fn ensure_find_window(&mut self) {
        if !self.find_hwnd.is_null() {
            return;
        }
        let title = wide("Find and Replace");
        let class = wide(FIND_CLASS);
        self.find_hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_CONTROLPARENT,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN,
            0,
            0,
            self.scale(500),
            self.scale(220),
            self.main,
            null_mut(),
            self.hinst,
            self as *mut App as *const c_void,
        );
        if self.find_hwnd.is_null() {
            return;
        }

        let label_style = WS_CHILD | WS_VISIBLE;
        let edit_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | (ES_AUTOHSCROLL as u32);
        let button_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | (BS_PUSHBUTTON as u32);
        let default_button_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | (BS_DEFPUSHBUTTON as u32);
        let check_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | (BS_AUTOCHECKBOX as u32);

        let find_label = self.child(
            self.find_hwnd,
            "STATIC",
            "Find:",
            label_style,
            0,
            self.scale(12),
            self.scale(17),
            self.scale(82),
            self.scale(20),
            0,
        );
        self.find_edit = self.child(
            self.find_hwnd,
            "EDIT",
            "",
            edit_style,
            WS_EX_CLIENTEDGE,
            self.scale(98),
            self.scale(13),
            self.scale(200),
            self.scale(24),
            ID_FIND_EDIT,
        );
        let replace_label = self.child(
            self.find_hwnd,
            "STATIC",
            "Replace with:",
            label_style,
            0,
            self.scale(12),
            self.scale(51),
            self.scale(84),
            self.scale(20),
            0,
        );
        self.replace_edit = self.child(
            self.find_hwnd,
            "EDIT",
            "",
            edit_style,
            WS_EX_CLIENTEDGE,
            self.scale(98),
            self.scale(47),
            self.scale(200),
            self.scale(24),
            ID_REPLACE_EDIT,
        );
        self.find_case = self.child(
            self.find_hwnd,
            "BUTTON",
            "Match case",
            check_style,
            0,
            self.scale(98),
            self.scale(82),
            self.scale(130),
            self.scale(22),
            ID_FIND_MATCH_CASE,
        );
        let find_btn = self.child(
            self.find_hwnd,
            "BUTTON",
            "Find Next",
            default_button_style,
            0,
            0,
            0,
            0,
            0,
            ID_FIND_NEXT,
        );
        let replace_btn = self.child(
            self.find_hwnd,
            "BUTTON",
            "Replace",
            button_style,
            0,
            0,
            0,
            0,
            0,
            ID_FIND_REPLACE_ONE,
        );
        let replace_all_btn = self.child(
            self.find_hwnd,
            "BUTTON",
            "Replace All",
            button_style,
            0,
            0,
            0,
            0,
            0,
            ID_FIND_REPLACE_ALL,
        );
        let close_btn = self.child(
            self.find_hwnd,
            "BUTTON",
            "Close",
            button_style,
            0,
            0,
            0,
            0,
            0,
            ID_FIND_CLOSE,
        );

        for h in [
            find_label,
            replace_label,
            self.find_edit,
            self.replace_edit,
            self.find_case,
            find_btn,
            replace_btn,
            replace_all_btn,
            close_btn,
        ] {
            self.set_ui_font(h);
        }
        self.layout_find_window();
        self.set_find_buttons(replace_btn, replace_all_btn);
    }

    unsafe fn set_find_buttons(&mut self, _replace: HWND, _replace_all: HWND) {}

    unsafe fn layout_find_window(&self) {
        if self.find_hwnd.is_null() {
            return;
        }
        let mut rc: RECT = zeroed();
        GetClientRect(self.find_hwnd, &mut rc);
        let w = rc.right;
        let btn_w = self.scale(96);
        let btn_h = self.scale(26);
        let btn_x = (w - btn_w - self.scale(12)).max(self.scale(280));
        let edit_x = self.scale(98);
        let edit_w = (btn_x - edit_x - self.scale(12)).max(self.scale(100));
        let edit_h = self.scale(24);

        MoveWindow(self.find_edit, edit_x, self.scale(13), edit_w, edit_h, 1);
        MoveWindow(self.replace_edit, edit_x, self.scale(47), edit_w, edit_h, 1);
        MoveWindow(
            self.find_case,
            edit_x,
            self.scale(82),
            self.scale(130),
            self.scale(22),
            1,
        );
        if let Some(h) = self.find_button(ID_FIND_NEXT) {
            MoveWindow(h, btn_x, self.scale(12), btn_w, btn_h, 1);
        }
        if let Some(h) = self.find_button(ID_FIND_REPLACE_ONE) {
            MoveWindow(h, btn_x, self.scale(44), btn_w, btn_h, 1);
        }
        if let Some(h) = self.find_button(ID_FIND_REPLACE_ALL) {
            MoveWindow(h, btn_x, self.scale(76), btn_w, btn_h, 1);
        }
        if let Some(h) = self.find_button(ID_FIND_CLOSE) {
            MoveWindow(h, btn_x, self.scale(118), btn_w, btn_h, 1);
        }
    }

    unsafe fn find_button(&self, id: u32) -> Option<HWND> {
        let h = GetDlgItem(self.find_hwnd, id as i32);
        if h.is_null() {
            None
        } else {
            Some(h)
        }
    }

    unsafe fn show_find_window(&mut self, replace_mode: bool) {
        self.ensure_find_window();
        if self.find_hwnd.is_null() {
            return;
        }
        self.layout_find_window();
        let mut rc: RECT = zeroed();
        GetWindowRect(self.main, &mut rc);
        let w = self.scale(500);
        let h = self.scale(220);
        let x = rc.left + ((rc.right - rc.left) - w) / 2;
        let y = rc.top + self.scale(80);
        SetWindowPos(
            self.find_hwnd,
            HWND_TOP,
            x.max(0),
            y.max(0),
            w,
            h,
            SWP_SHOWWINDOW,
        );
        ShowWindow(self.find_hwnd, SW_SHOWNORMAL);
        SetForegroundWindow(self.find_hwnd);
        let target = if replace_mode {
            self.replace_edit
        } else {
            self.find_edit
        };
        SetFocus(target);
        SendMessageW(target, RE_EM_SETSEL, 0, -1);
    }

    unsafe fn close_find(&mut self) {
        if !self.find_hwnd.is_null() {
            ShowWindow(self.find_hwnd, SW_HIDE);
        }
        if !self.edit.is_null() {
            SetFocus(self.edit);
        }
    }

    unsafe fn find_case_checked(&self) -> bool {
        if self.find_case.is_null() {
            return false;
        }
        SendMessageW(self.find_case, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED
    }

    unsafe fn find_in_range(
        &self,
        needle: &[u16],
        start: i32,
        match_case: bool,
    ) -> Option<(i32, i32)> {
        let mut ft: FINDTEXTEXW = zeroed();
        ft.chrg.cpMin = start;
        ft.chrg.cpMax = -1;
        ft.lpstrText = needle.as_ptr();
        let flags = RE_FR_DOWN | if match_case { RE_FR_MATCHCASE } else { 0 };
        let r = SendMessageW(
            self.edit,
            RE_EM_FINDTEXTEXW,
            flags as WPARAM,
            &mut ft as *mut _ as LPARAM,
        );
        if r >= 0 && ft.chrgText.cpMax > ft.chrgText.cpMin {
            Some((ft.chrgText.cpMin, ft.chrgText.cpMax))
        } else {
            None
        }
    }

    unsafe fn search_next(
        &mut self,
        needle: &[u16],
        match_case: bool,
        wrap: bool,
        notify: bool,
    ) -> bool {
        let mut sel: CHARRANGE = zeroed();
        SendMessageW(self.edit, RE_EM_EXGETSEL, 0, &mut sel as *mut _ as LPARAM);
        if let Some((start, end)) = self.find_in_range(needle, sel.cpMax, match_case) {
            self.select_text(start, end);
            return true;
        }
        if wrap {
            if let Some((start, end)) = self.find_in_range(needle, 0, match_case) {
                self.select_text(start, end);
                return true;
            }
        }
        if notify {
            self.no_find_result();
        }
        false
    }

    unsafe fn select_text(&self, cp_min: i32, cp_max: i32) {
        let mut ch = CHARRANGE {
            cpMin: cp_min,
            cpMax: cp_max,
        };
        SendMessageW(self.edit, RE_EM_EXSETSEL, 0, &mut ch as *mut _ as LPARAM);
        SendMessageW(self.edit, RE_EM_SCROLLCARET, 0, 0);
    }

    unsafe fn no_find_result(&self) {
        let owner = if !self.find_hwnd.is_null() && IsWindowVisible(self.find_hwnd) != 0 {
            self.find_hwnd
        } else {
            self.main
        };
        msg_box(
            owner,
            "The text was not found.",
            WINDOW_TITLE,
            MB_OK | MB_ICONINFORMATION,
        );
    }

    unsafe fn find_next_clicked(&mut self) {
        let needle = read_control_text(self.find_edit);
        if needle.len() <= 1 {
            msg_box(
                self.find_hwnd,
                "Enter the text to find.",
                WINDOW_TITLE,
                MB_OK | MB_ICONINFORMATION,
            );
            SetFocus(self.find_edit);
            return;
        }
        let mc = self.find_case_checked();
        self.last_find = needle.clone();
        self.search_next(&needle, mc, true, true);
    }

    unsafe fn find_next_with_last(&mut self) {
        if self.last_find.len() <= 1 {
            let t = read_control_text(self.find_edit);
            if t.len() > 1 {
                self.last_find = t;
            } else {
                self.show_find_window(false);
                return;
            }
        }
        let mc = self.find_case_checked();
        let needle = self.last_find.clone();
        self.search_next(&needle, mc, true, true);
    }

    unsafe fn get_selection_text(&self) -> String {
        let mut ch: CHARRANGE = zeroed();
        SendMessageW(self.edit, RE_EM_EXGETSEL, 0, &mut ch as *mut _ as LPARAM);
        if ch.cpMax <= ch.cpMin {
            return String::new();
        }
        let len = (ch.cpMax - ch.cpMin) as usize;
        let mut buf = vec![0u16; len + 1];
        let mut tr = TEXTRANGEW {
            chrg: ch,
            lpstrText: buf.as_mut_ptr(),
        };
        SendMessageW(
            self.edit,
            RE_EM_GETTEXTRANGE,
            0,
            &mut tr as *mut _ as LPARAM,
        );
        String::from_utf16_lossy(&buf[..len])
    }

    unsafe fn replace_one(&mut self) {
        let needle = read_control_text(self.find_edit);
        if needle.len() <= 1 {
            msg_box(
                self.find_hwnd,
                "Enter the text to find.",
                WINDOW_TITLE,
                MB_OK | MB_ICONINFORMATION,
            );
            SetFocus(self.find_edit);
            return;
        }
        let replacement = read_control_text(self.replace_edit);
        let mc = self.find_case_checked();
        self.last_find = needle.clone();
        let needle_str = wide_slice(&needle);
        let selected = self.get_selection_text();
        let matches = if selected.is_empty() {
            false
        } else if mc {
            selected == needle_str
        } else {
            selected.to_lowercase() == needle_str.to_lowercase()
        };
        if matches {
            SendMessageW(
                self.edit,
                RE_EM_REPLACESEL,
                1,
                replacement.as_ptr() as LPARAM,
            );
            self.search_next(&needle, mc, true, false);
        } else {
            self.search_next(&needle, mc, true, true);
        }
    }

    unsafe fn replace_all(&mut self) {
        let needle = read_control_text(self.find_edit);
        if needle.len() <= 1 {
            msg_box(
                self.find_hwnd,
                "Enter the text to find.",
                WINDOW_TITLE,
                MB_OK | MB_ICONINFORMATION,
            );
            SetFocus(self.find_edit);
            return;
        }
        let replacement = read_control_text(self.replace_edit);
        let mc = self.find_case_checked();
        self.last_find = needle.clone();
        let mut count = 0u32;
        let mut start = 0i32;
        for _ in 0..200_000 {
            let Some((s, e)) = self.find_in_range(&needle, start, mc) else {
                break;
            };
            self.select_text(s, e);
            SendMessageW(
                self.edit,
                RE_EM_REPLACESEL,
                1,
                replacement.as_ptr() as LPARAM,
            );
            let mut after: CHARRANGE = zeroed();
            SendMessageW(self.edit, RE_EM_EXGETSEL, 0, &mut after as *mut _ as LPARAM);
            start = after.cpMax.max(s);
            count += 1;
        }
        let text = if count == 0 {
            "The text was not found.".to_string()
        } else {
            format!(
                "Replaced {} occurrence{}.",
                count,
                if count == 1 { "" } else { "s" }
            )
        };
        msg_box(
            self.find_hwnd,
            &text,
            WINDOW_TITLE,
            MB_OK | MB_ICONINFORMATION,
        );
        self.refresh_title();
        self.refresh_status();
    }
}

unsafe fn filter_string(pairs: &[(&str, &str)]) -> Vec<u16> {
    let mut out = Vec::new();
    for (label, pattern) in pairs {
        out.extend(label.encode_utf16());
        out.push(0);
        out.extend(pattern.encode_utf16());
        out.push(0);
    }
    out.push(0);
    out
}

unsafe fn read_control_text(hwnd: HWND) -> Vec<u16> {
    if hwnd.is_null() {
        return vec![0];
    }
    let len = GetWindowTextLengthW(hwnd).max(0) as usize;
    let mut buf = vec![0u16; len + 1];
    let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), len as i32 + 1).max(0) as usize;
    buf.truncate(n + 1);
    buf
}

unsafe extern "system" fn enum_font_proc(
    lf: *const LOGFONTW,
    _tm: *const TEXTMETRICW,
    _font_type: u32,
    lparam: LPARAM,
) -> i32 {
    if lf.is_null() || lparam == 0 {
        return 1;
    }
    let set = &mut *(lparam as *mut BTreeSet<String>);
    let name = wide_slice(&(*lf).lfFaceName);
    if !name.is_empty() && !name.starts_with('@') {
        set.insert(name);
    }
    1
}

unsafe extern "system" fn stream_in_callback(
    cookie: usize,
    pb_buff: *mut u8,
    cb: i32,
    pcb: *mut i32,
) -> u32 {
    let reader = &mut *(cookie as *mut StreamReader);
    let remaining = reader.data.len().saturating_sub(reader.pos);
    let n = remaining.min(cb.max(0) as usize);
    if n > 0 {
        std::ptr::copy_nonoverlapping(reader.data.as_ptr().add(reader.pos), pb_buff, n);
        reader.pos += n;
    }
    if !pcb.is_null() {
        *pcb = n as i32;
    }
    0
}

unsafe extern "system" fn stream_out_callback(
    cookie: usize,
    pb_buff: *mut u8,
    cb: i32,
    pcb: *mut i32,
) -> u32 {
    let writer = &mut *(cookie as *mut StreamWriter);
    let n = cb.max(0) as usize;
    if n > 0 && !pb_buff.is_null() {
        writer
            .data
            .extend_from_slice(std::slice::from_raw_parts(pb_buff, n));
    }
    if !pcb.is_null() {
        *pcb = n as i32;
    }
    0
}

unsafe fn decode_text(bytes: &[u8]) -> String {
    if bytes.is_empty()
        || bytes.starts_with(&[0xEF, 0xBB, 0xBF])
        || bytes.starts_with(&[0xFF, 0xFE])
        || bytes.starts_with(&[0xFE, 0xFF])
        || std::str::from_utf8(bytes).is_ok()
    {
        return app_core::decode_text_bytes(bytes);
    }
    let len = MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), bytes.len() as i32, null_mut(), 0);
    if len <= 0 {
        return app_core::decode_text_bytes(bytes);
    }
    let mut buf = vec![0u16; len as usize];
    let written = MultiByteToWideChar(
        CP_ACP,
        0,
        bytes.as_ptr(),
        bytes.len() as i32,
        buf.as_mut_ptr(),
        len,
    );
    String::from_utf16_lossy(&buf[..written.max(0) as usize])
}

unsafe fn save_rtf(edit: HWND, path: &Path) -> Result<(), String> {
    let mut writer = StreamWriter {
        data: Vec::with_capacity(4096),
    };
    let mut es = EDITSTREAM {
        dwCookie: &mut writer as *mut _ as usize,
        dwError: 0,
        pfnCallback: Some(stream_out_callback),
    };
    let written = SendMessageW(
        edit,
        RE_EM_STREAMOUT,
        RE_SF_RTF as WPARAM,
        &mut es as *mut _ as LPARAM,
    );
    if es.dwError != 0 || written <= 0 {
        return Err("RichEdit could not produce RTF output.".to_string());
    }
    while writer.data.last() == Some(&0) {
        writer.data.pop();
    }
    fs::write(path, &writer.data).map_err(|e| e.to_string())
}

unsafe fn save_text(edit: HWND, path: &Path) -> Result<(), String> {
    let len = GetWindowTextLengthW(edit).max(0) as usize;
    let mut buf = vec![0u16; len + 1];
    let n = GetWindowTextW(edit, buf.as_mut_ptr(), len as i32 + 1).max(0) as usize;
    let text = String::from_utf16_lossy(&buf[..n]);
    fs::write(path, text.as_bytes()).map_err(|e| e.to_string())
}

impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            self.release_fonts();
        }
    }
}

unsafe fn run() {
    let hinst = GetModuleHandleW(null());
    let msftedit = wide("Msftedit.dll");
    if LoadLibraryW(msftedit.as_ptr()).is_null() {
        msg_box(
            null_mut(),
            "Msftedit.dll could not be loaded. Padrs needs the Windows RichEdit control.",
            WINDOW_TITLE,
            MB_OK | MB_ICONERROR,
        );
        return;
    }
    let _ = OleInitialize(null());

    let icc = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES | ICC_BAR_CLASSES,
    };
    InitCommonControlsEx(&icc);

    register_classes(hinst);
    let app = Box::new(App::new(hinst));
    let app_ptr = Box::into_raw(app);

    let dpi = GetDpiForSystem().max(96);
    let main_w = scale_for(1120, dpi);
    let main_h = scale_for(780, dpi);
    let saved_pos = load_window_position();
    let (x, y, width, height) = match saved_pos {
        Some(pos) => (pos.x, pos.y, pos.width, pos.height),
        None => (CW_USEDEFAULT, CW_USEDEFAULT, main_w, main_h),
    };
    let class = wide(MAIN_CLASS);
    let title = wide(WINDOW_TITLE);
    let hwnd = CreateWindowExW(
        0,
        class.as_ptr(),
        title.as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        x,
        y,
        width,
        height,
        null_mut(),
        null_mut(),
        hinst,
        app_ptr as *const c_void,
    );
    if hwnd.is_null() {
        drop(Box::from_raw(app_ptr));
        return;
    }
    apply_title_bar_theme(hwnd);

    let show_cmd = if saved_pos.map(|p| p.maximized).unwrap_or(false) {
        SW_SHOWMAXIMIZED
    } else {
        SW_SHOW
    };
    ShowWindow(hwnd, show_cmd);
    UpdateWindow(hwnd);
    SetFocus((*app_ptr).edit);

    if let Some(arg) = std::env::args_os().nth(1) {
        let path = PathBuf::from(arg);
        if let Err(err) = (*app_ptr).load_path(&path) {
            msg_box(
                (*app_ptr).main,
                &format!("Could not open the file:\n{}", err),
                WINDOW_TITLE,
                MB_OK | MB_ICONERROR,
            );
        }
        SetFocus((*app_ptr).edit);
    }

    let mut msg: MSG = zeroed();
    loop {
        let ret = GetMessageW(&mut msg, null_mut(), 0, 0);
        if ret <= 0 {
            break;
        }
        let find_hwnd = (*app_ptr).find_hwnd;
        if !find_hwnd.is_null()
            && IsWindowVisible(find_hwnd) != 0
            && IsDialogMessageW(find_hwnd, &msg) != 0
        {
            continue;
        }
        if TranslateAcceleratorW((*app_ptr).main, (*app_ptr).accel, &msg) != 0 {
            continue;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    let _ = Box::from_raw(app_ptr);
}

fn main() {
    unsafe {
        run();
    }
}
