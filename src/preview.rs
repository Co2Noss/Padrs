//! Print preview window for Padrs.
//!
//! Renders RichEdit pages with `EM_FORMATRANGE` into a memory bitmap at screen
//! resolution (96 DPI) using the default printer's paper size when one is
//! installed, or US Letter as a fallback. The resulting page bitmap is scaled
//! into a modeless preview window with Print, Previous, Next, and Close buttons.

use crate::richedit::*;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering};

use windows_sys::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleBitmap, CreateCompatibleDC, CreateDCW, CreateFontW,
    CreateSolidBrush, DeleteDC, DeleteObject, EndPaint, FillRect, GetDC, GetDeviceCaps,
    GetSysColorBrush, InvalidateRect, ReleaseDC, SelectObject, SetBkColor, SetStretchBltMode,
    SetTextColor, StretchBlt, UpdateWindow, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE,
    DEFAULT_CHARSET, DEFAULT_PITCH, FF_DONTCARE, FW_BOLD, FW_NORMAL, HALFTONE, HBITMAP, HBRUSH,
    HDC, HFONT, HGDIOBJ, HORZRES, LOGPIXELSX, LOGPIXELSY, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY,
    VERTRES,
};
use windows_sys::Win32::Graphics::Printing::GetDefaultPrinterW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const PREVIEW_CLASS: &str = "PadrsPreview";
const PREVIEW_TITLE: &str = "Print Preview - Padrs";

const ID_PREV: u32 = 101;
const ID_NEXT: u32 = 102;
const ID_PRINT: u32 = 103;
const ID_CLOSE: u32 = 104;
const ID_PAGE_LABEL: u32 = 105;
const IDOK_U32: u32 = IDOK as u32;
const IDCANCEL_U32: u32 = IDCANCEL as u32;

// Static control styles (WinUser.h).
const SS_CENTER: u32 = 0x0000_0001;
const SS_CENTERIMAGE: u32 = 0x0000_0200;

const MAX_PAGES: usize = 999;
const LETTER_W_TWIPS: i32 = 12240;
const LETTER_H_TWIPS: i32 = 15840;

const COL_TOOLBAR_BG: COLORREF = rgb(243, 245, 248);
const COL_TOOLBAR_BORDER: COLORREF = rgb(197, 205, 216);
const COL_PREVIEW_BG: COLORREF = rgb(224, 228, 233);
const COL_PAGE_BORDER: COLORREF = rgb(145, 152, 162);
const COL_PAGE_SHADOW: COLORREF = rgb(188, 193, 201);
const COL_TEXT: COLORREF = rgb(40, 48, 58);

static ACTIVE_PREVIEW: AtomicIsize = AtomicIsize::new(0);

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn scale_px(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

struct PreviewState {
    parent: HWND,
    edit: HWND,
    hinst: HINSTANCE,
    dpi: u32,
    print_cmd: u32,
    margin_twips: i32,
    page: usize,
    page_starts: Vec<i32>,
    page_w: i32,
    page_h: i32,
    render_w: i32,
    render_h: i32,
    mem_dc: HDC,
    bitmap: HBITMAP,
    old_bitmap: HGDIOBJ,
    font: HFONT,
    label_font: HFONT,
    toolbar_brush: HBRUSH,
    btn_print: HWND,
    btn_prev: HWND,
    btn_next: HWND,
    btn_close: HWND,
    label: HWND,
    ready: bool,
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

unsafe fn create_fonts(dpi: u32) -> (HFONT, HFONT) {
    let face = wide("Segoe UI");
    let height = -((9.0 * dpi as f32 / 72.0).round() as i32).max(1);
    let ui = CreateFontW(
        height,
        0,
        0,
        0,
        FW_NORMAL as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        (DEFAULT_PITCH | FF_DONTCARE) as u32,
        face.as_ptr(),
    );
    let bold = CreateFontW(
        height,
        0,
        0,
        0,
        FW_BOLD as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        (DEFAULT_PITCH | FF_DONTCARE) as u32,
        face.as_ptr(),
    );
    (ui, bold)
}

unsafe fn create_child(
    parent: HWND,
    hinst: HINSTANCE,
    class: &str,
    text: &str,
    style: u32,
    id: u32,
) -> HWND {
    let cls = wide(class);
    let txt = wide(text);
    CreateWindowExW(
        0,
        cls.as_ptr(),
        txt.as_ptr(),
        style,
        0,
        0,
        0,
        0,
        parent,
        id as usize as HMENU,
        hinst,
        null(),
    )
}

/// Register the preview window class. Safe to call more than once.
pub unsafe fn register_preview_class(hinst: HINSTANCE, cursor: HCURSOR) -> bool {
    let class = wide(PREVIEW_CLASS);
    let mut existing: WNDCLASSEXW = zeroed();
    existing.cbSize = size_of::<WNDCLASSEXW>() as u32;
    if GetClassInfoExW(hinst, class.as_ptr(), &mut existing) != 0 {
        return true;
    }

    let mut wc: WNDCLASSEXW = zeroed();
    wc.cbSize = size_of::<WNDCLASSEXW>() as u32;
    wc.style = CS_HREDRAW | CS_VREDRAW;
    wc.lpfnWndProc = Some(preview_wndproc);
    wc.hInstance = hinst;
    #[allow(clippy::manual_dangling_ptr)]
    let icon = LoadIconW(hinst, 1 as *const u16);
    wc.hIcon = if icon.is_null() {
        LoadIconW(null_mut(), IDI_APPLICATION)
    } else {
        icon
    };
    wc.hIconSm = wc.hIcon;
    wc.hCursor = if cursor.is_null() {
        LoadCursorW(null_mut(), IDC_ARROW)
    } else {
        cursor
    };
    wc.hbrBackground = null_mut();
    wc.lpszClassName = class.as_ptr();
    RegisterClassExW(&wc) != 0
}

/// Create or bring forward the print-preview window for `parent`.
pub unsafe fn show_preview(
    parent: HWND,
    edit: HWND,
    hinst: HINSTANCE,
    dpi: u32,
    print_cmd: u32,
    margin_twips: i32,
) -> HWND {
    let dpi = dpi.max(96);

    let active = ACTIVE_PREVIEW.load(Ordering::Relaxed) as HWND;
    if !active.is_null() && IsWindow(active) != 0 {
        let ptr = GetWindowLongPtrW(active, GWLP_USERDATA) as *mut PreviewState;
        if !ptr.is_null() && (*ptr).parent == parent {
            (*ptr).margin_twips = margin_twips;
            refresh_document(active, &mut *ptr);
            if IsIconic(active) != 0 {
                ShowWindow(active, SW_RESTORE);
            } else {
                ShowWindow(active, SW_SHOW);
            }
            SetForegroundWindow(active);
            return active;
        }
    }

    if !register_preview_class(hinst, LoadCursorW(null_mut(), IDC_ARROW)) {
        return null_mut();
    }

    let class = wide(PREVIEW_CLASS);
    let title = wide(PREVIEW_TITLE);
    let width = scale_px(900, dpi).max(600);
    let height = scale_px(760, dpi).max(480);
    let mut parent_rect: RECT = zeroed();
    GetWindowRect(parent, &mut parent_rect);
    let parent_w = (parent_rect.right - parent_rect.left).max(1);
    let parent_h = (parent_rect.bottom - parent_rect.top).max(1);
    let x = parent_rect.left + (parent_w - width) / 2;
    let y = parent_rect.top + (parent_h - height) / 2;

    let state = Box::new(PreviewState {
        parent,
        edit,
        hinst,
        dpi,
        print_cmd,
        margin_twips,
        page: 0,
        page_starts: Vec::new(),
        page_w: LETTER_W_TWIPS,
        page_h: LETTER_H_TWIPS,
        render_w: 816,
        render_h: 1056,
        mem_dc: null_mut(),
        bitmap: null_mut(),
        old_bitmap: null_mut(),
        font: null_mut(),
        label_font: null_mut(),
        toolbar_brush: null_mut(),
        btn_print: null_mut(),
        btn_prev: null_mut(),
        btn_next: null_mut(),
        btn_close: null_mut(),
        label: null_mut(),
        ready: false,
    });
    let state_ptr = Box::into_raw(state);

    let hwnd = CreateWindowExW(
        WS_EX_CONTROLPARENT,
        class.as_ptr(),
        title.as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        x,
        y,
        width,
        height,
        parent,
        null_mut(),
        hinst,
        state_ptr as *const c_void,
    );
    if hwnd.is_null() {
        drop(Box::from_raw(state_ptr));
        return null_mut();
    }

    ACTIVE_PREVIEW.store(hwnd as isize, Ordering::Relaxed);
    ShowWindow(hwnd, SW_SHOW);
    UpdateWindow(hwnd);
    SetForegroundWindow(hwnd);
    hwnd
}

/// Returns the paper size in twips from the default printer, or US Letter.
unsafe fn page_size_twips() -> (i32, i32) {
    let mut needed: u32 = 0;
    GetDefaultPrinterW(null_mut(), &mut needed);
    if needed > 0 {
        let mut buf = vec![0u16; needed as usize];
        if GetDefaultPrinterW(buf.as_mut_ptr(), &mut needed) != 0 {
            let driver = wide("WINSPOOL");
            let printer_dc = CreateDCW(driver.as_ptr(), buf.as_ptr(), null(), null());
            if !printer_dc.is_null() {
                let dpi_x = GetDeviceCaps(printer_dc, LOGPIXELSX as i32).max(1);
                let dpi_y = GetDeviceCaps(printer_dc, LOGPIXELSY as i32).max(1);
                let px_w = GetDeviceCaps(printer_dc, HORZRES as i32);
                let px_h = GetDeviceCaps(printer_dc, VERTRES as i32);
                DeleteDC(printer_dc);
                if px_w > 0 && px_h > 0 {
                    let w = ((px_w as i64 * 1440 + dpi_x as i64 / 2) / dpi_x as i64) as i32;
                    let h = ((px_h as i64 * 1440 + dpi_y as i64 / 2) / dpi_y as i64) as i32;
                    if w >= 2880 && h >= 2880 {
                        return (w, h);
                    }
                }
            }
        }
    }
    (LETTER_W_TWIPS, LETTER_H_TWIPS)
}

unsafe fn fill_bitmap_white(state: &PreviewState) {
    if state.mem_dc.is_null() {
        return;
    }
    let rc = RECT {
        left: 0,
        top: 0,
        right: state.render_w,
        bottom: state.render_h,
    };
    let white = CreateSolidBrush(rgb(255, 255, 255));
    FillRect(state.mem_dc, &rc, white);
    DeleteObject(white as HGDIOBJ);
}

unsafe fn format_page(
    edit: HWND,
    hdc: HDC,
    page_w: i32,
    page_h: i32,
    cp_min: i32,
    margin: i32,
) -> i32 {
    let mut fr: FORMATRANGE = zeroed();
    fr.hdc = hdc;
    fr.hdcTarget = hdc;
    let max_margin = ((page_w.min(page_h) - 360) / 2).max(0);
    let margin = margin.clamp(0, max_margin);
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
    SendMessageW(edit, RE_EM_FORMATRANGE, 1, &mut fr as *mut _ as LPARAM) as i32
}

unsafe fn update_controls(state: &PreviewState) {
    let pages = state.page_starts.len().max(1);
    if !state.label.is_null() {
        let text = format!("Page {} of {}", state.page + 1, pages);
        let w = wide(&text);
        SetWindowTextW(state.label, w.as_ptr());
    }
    if !state.btn_prev.is_null() {
        EnableWindow(state.btn_prev, if state.page > 0 { 1 } else { 0 });
    }
    if !state.btn_next.is_null() {
        EnableWindow(state.btn_next, if state.page + 1 < pages { 1 } else { 0 });
    }
}

unsafe fn render_current_page(state: &PreviewState) {
    if state.mem_dc.is_null() || state.page_starts.is_empty() {
        return;
    }
    let cp_min = *state.page_starts.get(state.page).unwrap_or(&0);
    fill_bitmap_white(state);
    if state.edit.is_null() || IsWindow(state.edit) == 0 {
        return;
    }
    SendMessageW(state.edit, WM_SETREDRAW, 0, 0);
    let _ = format_page(
        state.edit,
        state.mem_dc,
        state.page_w,
        state.page_h,
        cp_min,
        state.margin_twips,
    );
    SendMessageW(state.edit, RE_EM_FORMATRANGE, 0, 0);
    SendMessageW(state.edit, WM_SETREDRAW, 1, 0);
    InvalidateRect(state.edit, null(), 1);
}

/// Measure all page breaks and render the selected page.
unsafe fn refresh_document(hwnd: HWND, state: &mut PreviewState) {
    state.page_starts.clear();
    state.page_starts.push(0);

    if state.mem_dc.is_null() || state.edit.is_null() || IsWindow(state.edit) == 0 {
        let pages = state.page_starts.len();
        if state.page >= pages {
            state.page = pages - 1;
        }
        update_controls(state);
        InvalidateRect(hwnd, null(), 0);
        return;
    }

    let text_len = GetWindowTextLengthW(state.edit).max(0);
    let mut cp_min = 0i32;

    SendMessageW(state.edit, WM_SETREDRAW, 0, 0);
    loop {
        fill_bitmap_white(state);
        let next = format_page(
            state.edit,
            state.mem_dc,
            state.page_w,
            state.page_h,
            cp_min,
            state.margin_twips,
        );
        if next <= cp_min || next >= text_len || state.page_starts.len() >= MAX_PAGES {
            break;
        }
        cp_min = next;
        state.page_starts.push(cp_min);
    }
    SendMessageW(state.edit, RE_EM_FORMATRANGE, 0, 0);
    SendMessageW(state.edit, WM_SETREDRAW, 1, 0);
    InvalidateRect(state.edit, null(), 1);

    let pages = state.page_starts.len().max(1);
    if state.page >= pages {
        state.page = pages - 1;
    }
    render_current_page(state);
    update_controls(state);
    InvalidateRect(hwnd, null(), 0);
}

unsafe fn init_preview(hwnd: HWND, state: &mut PreviewState) -> bool {
    let (page_w, page_h) = page_size_twips();
    state.page_w = page_w;
    state.page_h = page_h;

    let render_w = ((page_w as i64 * 96 + 720) / 1440).clamp(320, 2000) as i32;
    let render_h = ((page_h as i64 * 96 + 720) / 1440).clamp(400, 2600) as i32;
    state.render_w = render_w;
    state.render_h = render_h;

    let screen_dc = GetDC(hwnd);
    if screen_dc.is_null() {
        return false;
    }
    let mem_dc = CreateCompatibleDC(screen_dc);
    let bitmap = CreateCompatibleBitmap(screen_dc, render_w, render_h);
    ReleaseDC(hwnd, screen_dc);
    if mem_dc.is_null() || bitmap.is_null() {
        if !mem_dc.is_null() {
            DeleteDC(mem_dc);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap as HGDIOBJ);
        }
        return false;
    }
    let old_bitmap = SelectObject(mem_dc, bitmap as HGDIOBJ);
    state.mem_dc = mem_dc;
    state.bitmap = bitmap;
    state.old_bitmap = old_bitmap;

    refresh_document(hwnd, state);
    state.ready = true;
    true
}

unsafe fn layout_controls(state: &PreviewState) {
    let y = scale_px(10, state.dpi);
    let h = scale_px(26, state.dpi);
    let gap = scale_px(6, state.dpi);
    let mut x = scale_px(12, state.dpi);
    for (btn, logical_w) in [
        (state.btn_print, 80),
        (state.btn_prev, 78),
        (state.btn_next, 60),
        (state.btn_close, 58),
    ] {
        if !btn.is_null() {
            let w = scale_px(logical_w, state.dpi);
            MoveWindow(btn, x, y, w, h, 1);
            x += w + gap;
        }
    }
    if !state.label.is_null() {
        MoveWindow(
            state.label,
            x + scale_px(8, state.dpi),
            y,
            scale_px(140, state.dpi),
            h,
            1,
        );
    }
}

unsafe fn paint_preview(hwnd: HWND, state: &PreviewState) {
    let mut ps: PAINTSTRUCT = zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    if hdc.is_null() {
        return;
    }
    let mut rc: RECT = zeroed();
    GetClientRect(hwnd, &mut rc);
    let toolbar_h = scale_px(46, state.dpi);
    let border = scale_px(1, state.dpi).max(1);

    fill_box(hdc, 0, 0, rc.right, toolbar_h, COL_TOOLBAR_BG);
    fill_box(
        hdc,
        0,
        toolbar_h - border,
        rc.right,
        toolbar_h,
        COL_TOOLBAR_BORDER,
    );
    fill_box(hdc, 0, toolbar_h, rc.right, rc.bottom, COL_PREVIEW_BG);

    if rc.bottom > toolbar_h && state.render_w > 0 && state.render_h > 0 {
        let pad = scale_px(24, state.dpi);
        let avail_w = (rc.right - pad * 2).max(40);
        let avail_h = ((rc.bottom - toolbar_h) - pad * 2).max(40);
        let sx = avail_w as f32 / state.render_w as f32;
        let sy = avail_h as f32 / state.render_h as f32;
        let s = sx.min(sy).max(0.01);
        let dw = ((state.render_w as f32 * s).round() as i32).max(1);
        let dh = ((state.render_h as f32 * s).round() as i32).max(1);
        let dx = (rc.right - dw) / 2;
        let body_h = rc.bottom - toolbar_h;
        let dy = toolbar_h + (body_h - dh).max(0) / 2;

        let shadow = scale_px(4, state.dpi).max(1);
        fill_box(
            hdc,
            dx + shadow,
            dy + shadow,
            dx + dw + shadow,
            dy + dh + shadow,
            COL_PAGE_SHADOW,
        );
        fill_box(
            hdc,
            dx - border,
            dy - border,
            dx + dw + border,
            dy + dh + border,
            COL_PAGE_BORDER,
        );
        fill_box(hdc, dx, dy, dx + dw, dy + dh, rgb(255, 255, 255));

        if !state.mem_dc.is_null() {
            let old_mode = SetStretchBltMode(hdc, HALFTONE);
            let _ = StretchBlt(
                hdc,
                dx,
                dy,
                dw,
                dh,
                state.mem_dc,
                0,
                0,
                state.render_w,
                state.render_h,
                SRCCOPY,
            );
            SetStretchBltMode(hdc, old_mode);
        }
    }
    EndPaint(hwnd, &ps);
}

unsafe fn go_to_page(hwnd: HWND, state: &mut PreviewState, page: usize, redraw_doc: bool) {
    let pages = state.page_starts.len().max(1);
    let page = page.min(pages - 1);
    if page == state.page && !redraw_doc {
        return;
    }
    state.page = page;
    render_current_page(state);
    update_controls(state);
    InvalidateRect(hwnd, null(), 0);
}

unsafe fn create_controls(hwnd: HWND, state: &mut PreviewState) {
    let (ui_font, label_font) = create_fonts(state.dpi);
    state.font = ui_font;
    state.label_font = label_font;

    let push = WS_CHILD | WS_VISIBLE | WS_TABSTOP | (BS_PUSHBUTTON as u32);
    let def_push = WS_CHILD | WS_VISIBLE | WS_TABSTOP | (BS_DEFPUSHBUTTON as u32);
    let static_style = WS_CHILD | WS_VISIBLE | SS_CENTER | SS_CENTERIMAGE;

    state.btn_print = create_child(hwnd, state.hinst, "BUTTON", "Print...", def_push, ID_PRINT);
    state.btn_prev = create_child(hwnd, state.hinst, "BUTTON", "Previous", push, ID_PREV);
    state.btn_next = create_child(hwnd, state.hinst, "BUTTON", "Next", push, ID_NEXT);
    state.btn_close = create_child(hwnd, state.hinst, "BUTTON", "Close", push, ID_CLOSE);
    state.label = create_child(
        hwnd,
        state.hinst,
        "STATIC",
        "Page 1 of 1",
        static_style,
        ID_PAGE_LABEL,
    );

    for h in [
        state.btn_print,
        state.btn_prev,
        state.btn_next,
        state.btn_close,
    ] {
        if !h.is_null() {
            SendMessageW(h, WM_SETFONT, state.font as WPARAM, 1);
        }
    }
    if !state.label.is_null() {
        SendMessageW(state.label, WM_SETFONT, state.label_font as WPARAM, 1);
    }
    layout_controls(state);
}

unsafe fn cleanup_state(state: &mut PreviewState) {
    if !state.mem_dc.is_null() {
        if !state.old_bitmap.is_null() {
            SelectObject(state.mem_dc, state.old_bitmap);
        }
        if !state.bitmap.is_null() {
            DeleteObject(state.bitmap as HGDIOBJ);
        }
        DeleteDC(state.mem_dc);
    } else if !state.bitmap.is_null() {
        DeleteObject(state.bitmap as HGDIOBJ);
    }
    state.bitmap = null_mut();
    state.old_bitmap = null_mut();
    state.mem_dc = null_mut();
    if !state.font.is_null() {
        DeleteObject(state.font as HGDIOBJ);
        state.font = null_mut();
    }
    if !state.label_font.is_null() {
        DeleteObject(state.label_font as HGDIOBJ);
        state.label_font = null_mut();
    }
    if !state.toolbar_brush.is_null() {
        DeleteObject(state.toolbar_brush as HGDIOBJ);
        state.toolbar_brush = null_mut();
    }
}

unsafe extern "system" fn preview_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = lparam as *const CREATESTRUCTW;
        if !cs.is_null() {
            let state = (*cs).lpCreateParams as *mut PreviewState;
            if !state.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
            }
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PreviewState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_CREATE => {
            create_controls(hwnd, state);
            state.toolbar_brush = CreateSolidBrush(COL_TOOLBAR_BG);
            let _ = init_preview(hwnd, state);
            0
        }
        WM_SIZE => {
            layout_controls(state);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_PAINT => {
            paint_preview(hwnd, state);
            0
        }
        WM_ERASEBKGND => 1,
        WM_CTLCOLORSTATIC => {
            let hdc = wparam as HDC;
            SetBkColor(hdc, COL_TOOLBAR_BG);
            SetTextColor(hdc, COL_TEXT);
            if state.toolbar_brush.is_null() {
                GetSysColorBrush(COLOR_BTNFACE) as LRESULT
            } else {
                state.toolbar_brush as LRESULT
            }
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as u32;
            match id {
                ID_PRINT => {
                    if !state.parent.is_null() && state.print_cmd != 0 {
                        PostMessageW(state.parent, WM_COMMAND, state.print_cmd as WPARAM, 0);
                    }
                }
                ID_PREV => {
                    if state.page > 0 {
                        go_to_page(hwnd, state, state.page - 1, false);
                    }
                }
                ID_NEXT => {
                    if state.page + 1 < state.page_starts.len().max(1) {
                        go_to_page(hwnd, state, state.page + 1, false);
                    }
                }
                ID_CLOSE | IDCANCEL_U32 => {
                    DestroyWindow(hwnd);
                }
                IDOK_U32 if !state.parent.is_null() && state.print_cmd != 0 => {
                    PostMessageW(state.parent, WM_COMMAND, state.print_cmd as WPARAM, 0);
                }
                _ => {}
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16;
            if delta < 0 {
                if state.page + 1 < state.page_starts.len().max(1) {
                    go_to_page(hwnd, state, state.page + 1, false);
                }
            } else if delta > 0 && state.page > 0 {
                go_to_page(hwnd, state, state.page - 1, false);
            }
            0
        }
        WM_ACTIVATE => {
            let active = (wparam & 0xFFFF) as u32 != 0;
            if active && state.ready {
                refresh_document(hwnd, state);
            }
            0
        }
        WM_GETMINMAXINFO => {
            let mmi = lparam as *mut MINMAXINFO;
            if !mmi.is_null() {
                (*mmi).ptMinTrackSize.x = scale_px(520, state.dpi);
                (*mmi).ptMinTrackSize.y = scale_px(420, state.dpi);
            }
            0
        }
        WM_DPICHANGED => {
            let new_dpi = ((wparam >> 16) & 0xFFFF) as u32;
            if new_dpi >= 96 {
                state.dpi = new_dpi;
            }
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
            layout_controls(state);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => 0,
        WM_NCDESTROY => {
            if ACTIVE_PREVIEW.load(Ordering::Relaxed) == hwnd as isize {
                ACTIVE_PREVIEW.store(0, Ordering::Relaxed);
            }
            cleanup_state(state);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
