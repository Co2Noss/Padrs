//! Horizontal ruler control for Padrs.
//!
//! The ruler is a small custom Win32 child window. It draws inch and eighth-inch
//! ticks, shades the page margins, and shows three draggable markers:
//! first-line indent, left indent, and right indent.
//!
//! All metric values are in twips (1 inch = 1440 twips). `margin_left` and
//! `page_width` describe the page; `left_indent` is measured from the left page
//! margin, `right_indent` is measured inward from the right page margin, and
//! `first_line_indent` is a signed offset from the left indent marker.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    GetLastError, COLORREF, ERROR_CLASS_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, POINT,
    RECT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect,
    Polygon, ScreenToClient, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE,
    DT_TOP, FF_DONTCARE, FW_NORMAL, HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID,
    SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const RULER_CLASS: &str = "PadrsRuler";
pub const RULER_ID: u32 = 2001;

/// Notification code sent in HIWORD(wparam) of WM_COMMAND when a marker moves.
pub const RULER_CHANGED: u32 = 0x0A00;

const TWIPS_PER_INCH: i32 = 1440;
const MIN_SPAN_TWIPS: i32 = 720;

const COL_BG: COLORREF = rgb(247, 249, 252);
const COL_MARGIN: COLORREF = rgb(233, 238, 245);
const COL_BORDER: COLORREF = rgb(201, 214, 228);
const COL_TICK: COLORREF = rgb(138, 154, 174);
const COL_TICK_MAJOR: COLORREF = rgb(81, 98, 116);
const COL_LABEL: COLORREF = rgb(81, 98, 116);
const COL_MARKER_BLUE: COLORREF = rgb(38, 108, 178);
const COL_MARKER_RIGHT: COLORREF = rgb(81, 98, 116);
const COL_MARKER_ACTIVE: COLORREF = rgb(216, 98, 42);
const COL_MARKER_BORDER: COLORREF = rgb(36, 49, 61);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RulerMetrics {
    /// Left page margin in twips.
    pub margin_left: i32,
    /// Page width in twips.
    pub page_width: i32,
    /// Left paragraph indent in twips, measured from the left page margin.
    pub left_indent: i32,
    /// Signed first-line offset in twips, relative to `left_indent`.
    pub first_line_indent: i32,
    /// Right paragraph indent in twips, measured inward from the right page margin.
    pub right_indent: i32,
}

impl RulerMetrics {
    fn left_marker_twips(&self) -> i32 {
        self.margin_left + self.left_indent
    }

    fn right_marker_twips(&self) -> i32 {
        self.page_width - self.margin_left - self.right_indent
    }

    fn first_marker_twips(&self) -> i32 {
        (self.margin_left + self.left_indent + self.first_line_indent)
            .clamp(self.margin_left, self.right_marker_twips())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Marker {
    FirstLine,
    Left,
    Right,
}

struct RulerState {
    id: u32,
    dpi: u32,
    font: HFONT,
    metrics: RulerMetrics,
    drag: Option<Marker>,
}

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn scale_px(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

/// Sensible page defaults: 0.5 inch left margin, 8.5 inch page, zero indents.
pub fn default_metrics(_dpi: u32) -> RulerMetrics {
    RulerMetrics {
        margin_left: 720,
        page_width: 12240,
        left_indent: 0,
        first_line_indent: 0,
        right_indent: 0,
    }
}

fn sanitize_metrics(metrics: RulerMetrics) -> RulerMetrics {
    let page_width = metrics.page_width.max(2880);
    let max_margin = ((page_width - MIN_SPAN_TWIPS) / 2).max(0);
    let margin_left = metrics.margin_left.clamp(0, max_margin);
    let usable = page_width - margin_left * 2;
    let left_indent = metrics
        .left_indent
        .clamp(0, (usable - MIN_SPAN_TWIPS).max(0));
    let right_space = (usable - left_indent - MIN_SPAN_TWIPS).max(0);
    let right_indent = metrics.right_indent.clamp(0, right_space);
    let left_marker = margin_left + left_indent;
    let right_marker = page_width - margin_left - right_indent;
    let first_line_indent = metrics
        .first_line_indent
        .clamp(-left_indent, (right_marker - left_marker).max(0));
    RulerMetrics {
        margin_left,
        page_width,
        left_indent,
        first_line_indent,
        right_indent,
    }
}

fn twips_to_x(twips: i32, width: i32, page_width: i32) -> i32 {
    if width <= 0 || page_width <= 0 {
        return 0;
    }
    ((twips as i64 * width as i64 + page_width as i64 / 2) / page_width as i64) as i32
}

fn x_to_twips(x: i32, width: i32, page_width: i32) -> i32 {
    if width <= 0 {
        return 0;
    }
    let x = x.clamp(0, width) as i64;
    ((x * page_width as i64 + width as i64 / 2) / width as i64) as i32
}

unsafe fn create_ruler_font(dpi: u32) -> HFONT {
    let height = -((8.0 * dpi as f32 / 72.0).round() as i32).max(1);
    let face = wide("Segoe UI");
    CreateFontW(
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
    )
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

unsafe fn fill_polygon(hdc: HDC, points: &[POINT], fill: COLORREF, border: COLORREF) {
    if points.len() < 3 {
        return;
    }
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_brush = SelectObject(hdc, brush as HGDIOBJ);
    let old_pen = SelectObject(hdc, pen as HGDIOBJ);
    Polygon(hdc, points.as_ptr(), points.len() as i32);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush as HGDIOBJ);
    DeleteObject(pen as HGDIOBJ);
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_ruler_text(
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
    let text = wide(text);
    DrawTextW(
        hdc,
        text.as_ptr(),
        -1,
        &mut rc,
        DT_CENTER | DT_TOP | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(hdc, old_font);
}

struct MarkerPositions {
    left: i32,
    first: i32,
    right: i32,
}

fn marker_positions(metrics: &RulerMetrics, width: i32) -> MarkerPositions {
    let clamp_x = |x: i32| x.clamp(0, (width - 1).max(0));
    MarkerPositions {
        left: clamp_x(twips_to_x(
            metrics.left_marker_twips(),
            width,
            metrics.page_width,
        )),
        first: clamp_x(twips_to_x(
            metrics.first_marker_twips(),
            width,
            metrics.page_width,
        )),
        right: clamp_x(twips_to_x(
            metrics.right_marker_twips(),
            width,
            metrics.page_width,
        )),
    }
}

fn marker_sizes(dpi: u32) -> (i32, i32, i32) {
    // (half width, triangle height, bottom inset)
    (
        scale_px(6, dpi).max(4),
        scale_px(8, dpi).max(5),
        scale_px(2, dpi).max(1),
    )
}

unsafe fn hit_marker(
    state: &RulerState,
    width: i32,
    height: i32,
    x: i32,
    y: i32,
) -> Option<Marker> {
    if width <= 0 || height <= 1 {
        return None;
    }
    let positions = marker_positions(&state.metrics, width);
    let (half, tri_h, inset) = marker_sizes(state.dpi);
    let bottom = height - inset;
    let top_limit = bottom - 2 * tri_h - scale_px(3, state.dpi);
    if y < top_limit || y > height {
        return None;
    }
    let reach = half + scale_px(3, state.dpi);

    // The right marker sits on the lower half of the ruler.
    if (x - positions.right).abs() <= reach && y >= bottom - tri_h - scale_px(2, state.dpi) {
        return Some(Marker::Right);
    }
    // Left marker occupies the lower triangle. First-line marker occupies the
    // upper triangle so overlapping markers stay individually clickable.
    if (x - positions.left).abs() <= reach && y >= bottom - tri_h - 1 {
        return Some(Marker::Left);
    }
    if (x - positions.first).abs() <= reach && y <= bottom - tri_h + 1 {
        return Some(Marker::FirstLine);
    }
    None
}

fn drag_to_twips(state: &mut RulerState, marker: Marker, x: i32, width: i32) -> bool {
    if width <= 0 {
        return false;
    }
    let twips = x_to_twips(x, width, state.metrics.page_width);
    let mut next = state.metrics;
    match marker {
        Marker::FirstLine => {
            let first = twips.clamp(
                next.margin_left,
                next.page_width - next.margin_left - next.right_indent,
            );
            next.first_line_indent = first - (next.margin_left + next.left_indent);
        }
        Marker::Left => {
            next.left_indent = twips - next.margin_left;
        }
        Marker::Right => {
            next.right_indent = next.page_width - next.margin_left - twips;
        }
    }
    let next = sanitize_metrics(next);
    if next == state.metrics {
        return false;
    }
    state.metrics = next;
    true
}

unsafe fn notify_parent(hwnd: HWND, state: &RulerState) {
    let parent = GetParent(hwnd);
    if parent.is_null() {
        return;
    }
    let wparam = ((RULER_CHANGED as usize & 0xFFFF) << 16) | (state.id as usize & 0xFFFF);
    SendMessageW(parent, WM_COMMAND, wparam, hwnd as LPARAM);
}

/// Registers the `PadrsRuler` window class. Safe to call more than once.
pub unsafe fn register_ruler_class(hinst: HINSTANCE, cursor: HCURSOR) -> bool {
    let class_name = wide(RULER_CLASS);
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
        lpfnWndProc: Some(ruler_wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: null_mut(),
        hCursor: cursor,
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: null_mut(),
    };
    let atom = RegisterClassExW(&wc);
    atom != 0 || GetLastError() == ERROR_CLASS_ALREADY_EXISTS
}

/// Creates a ruler child window. The caller positions it with MoveWindow.
pub unsafe fn create_ruler(parent: HWND, hinst: HINSTANCE, id: u32, dpi: u32) -> HWND {
    let dpi = dpi.max(96);
    let state = Box::new(RulerState {
        id,
        dpi,
        font: create_ruler_font(dpi),
        metrics: default_metrics(dpi),
        drag: None,
    });
    let state_ptr = Box::into_raw(state);
    let class_name = wide(RULER_CLASS);
    let title = wide("");
    let hwnd = CreateWindowExW(
        0,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_CHILD | WS_VISIBLE,
        0,
        0,
        0,
        0,
        parent,
        id as usize as HMENU,
        hinst,
        state_ptr as *const c_void,
    );
    if hwnd.is_null() {
        // WM_NCDESTROY did not run; reclaim the state directly.
        drop(Box::from_raw(state_ptr));
    }
    hwnd
}

pub unsafe fn set_metrics(hwnd: HWND, metrics: RulerMetrics) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RulerState;
    if ptr.is_null() {
        return;
    }
    let state = &mut *ptr;
    state.metrics = sanitize_metrics(metrics);
    InvalidateRect(hwnd, null(), 0);
}

pub unsafe fn get_metrics(hwnd: HWND) -> RulerMetrics {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RulerState;
    if ptr.is_null() {
        return default_metrics(96);
    }
    (*ptr).metrics
}

pub unsafe fn set_dpi(hwnd: HWND, dpi: u32) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RulerState;
    if ptr.is_null() {
        return;
    }
    let state = &mut *ptr;
    let dpi = dpi.max(96);
    if state.dpi == dpi {
        return;
    }
    state.dpi = dpi;
    if !state.font.is_null() {
        DeleteObject(state.font as HGDIOBJ);
    }
    state.font = create_ruler_font(dpi);
    InvalidateRect(hwnd, null(), 0);
}

unsafe fn paint_ruler(hwnd: HWND, state: &RulerState) {
    let mut ps: PAINTSTRUCT = zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    if hdc.is_null() {
        return;
    }
    let mut rc: RECT = zeroed();
    GetClientRect(hwnd, &mut rc);
    let width = rc.right;
    let height = rc.bottom;
    if width <= 0 || height <= 0 {
        EndPaint(hwnd, &ps);
        return;
    }

    let mem = CreateCompatibleDC(hdc);
    if mem.is_null() {
        EndPaint(hwnd, &ps);
        return;
    }
    let bmp = CreateCompatibleBitmap(hdc, width, height);
    let old_bmp = SelectObject(mem, bmp as HGDIOBJ);

    fill_box(mem, 0, 0, width, height, COL_BG);

    let metrics = state.metrics;
    let page_width = metrics.page_width.max(1);
    let left_margin_x = twips_to_x(metrics.margin_left, width, page_width).clamp(0, width);
    let right_margin_x =
        twips_to_x(page_width - metrics.margin_left, width, page_width).clamp(0, width);
    fill_box(mem, 0, 0, left_margin_x, height, COL_MARGIN);
    fill_box(mem, right_margin_x, 0, width, height, COL_MARGIN);

    // Bottom border.
    fill_box(
        mem,
        0,
        height - scale_px(1, state.dpi).max(1),
        width,
        height,
        COL_BORDER,
    );

    // Ticks every eighth inch, with taller half-inch and inch marks.
    let bottom = height - scale_px(2, state.dpi).max(1);
    let mut twips = 180;
    while twips < page_width {
        let x = twips_to_x(twips, width, page_width);
        if x >= 0 && x < width {
            let (tick_h, color) = if twips % TWIPS_PER_INCH == 0 {
                (scale_px(11, state.dpi).max(6), COL_TICK_MAJOR)
            } else if twips % 720 == 0 {
                (scale_px(8, state.dpi).max(4), COL_TICK)
            } else if twips % 360 == 0 {
                (scale_px(6, state.dpi).max(3), COL_TICK)
            } else {
                (scale_px(4, state.dpi).max(2), COL_TICK)
            };
            fill_box(mem, x, (bottom - tick_h).max(0), x + 1, bottom + 1, color);
        }
        twips += 180;
    }

    // Inch labels starting at 1.
    let label_top = scale_px(1, state.dpi);
    let label_bottom = label_top + scale_px(13, state.dpi).max(9);
    let label_half_width = scale_px(18, state.dpi).max(12);
    let mut inch = 1;
    while inch * TWIPS_PER_INCH < page_width {
        let x = twips_to_x(inch * TWIPS_PER_INCH, width, page_width);
        if x >= -label_half_width && x <= width + label_half_width {
            let text = inch.to_string();
            draw_ruler_text(
                mem,
                &text,
                x - label_half_width,
                label_top,
                x + label_half_width,
                label_bottom,
                COL_LABEL,
                state.font,
            );
        }
        inch += 1;
    }

    // Markers: first-line marker above, left and right markers below.
    let positions = marker_positions(&metrics, width);
    let (half, tri_h, inset) = marker_sizes(state.dpi);
    let marker_bottom = height - inset;
    let first_color = if state.drag == Some(Marker::FirstLine) {
        COL_MARKER_ACTIVE
    } else {
        COL_MARKER_BLUE
    };
    let left_color = if state.drag == Some(Marker::Left) {
        COL_MARKER_ACTIVE
    } else {
        COL_MARKER_BLUE
    };
    let right_color = if state.drag == Some(Marker::Right) {
        COL_MARKER_ACTIVE
    } else {
        COL_MARKER_RIGHT
    };

    let first_points = [
        POINT {
            x: positions.first,
            y: marker_bottom - tri_h,
        },
        POINT {
            x: positions.first - half,
            y: marker_bottom - 2 * tri_h,
        },
        POINT {
            x: positions.first + half,
            y: marker_bottom - 2 * tri_h,
        },
    ];
    fill_polygon(mem, &first_points, first_color, COL_MARKER_BORDER);

    let left_points = [
        POINT {
            x: positions.left,
            y: marker_bottom - tri_h,
        },
        POINT {
            x: positions.left - half,
            y: marker_bottom,
        },
        POINT {
            x: positions.left + half,
            y: marker_bottom,
        },
    ];
    fill_polygon(mem, &left_points, left_color, COL_MARKER_BORDER);

    let right_points = [
        POINT {
            x: positions.right,
            y: marker_bottom - tri_h,
        },
        POINT {
            x: positions.right - half,
            y: marker_bottom,
        },
        POINT {
            x: positions.right + half,
            y: marker_bottom,
        },
    ];
    fill_polygon(mem, &right_points, right_color, COL_MARKER_BORDER);

    BitBlt(hdc, 0, 0, width, height, mem, 0, 0, SRCCOPY);

    SelectObject(mem, old_bmp);
    DeleteObject(bmp as HGDIOBJ);
    DeleteDC(mem);
    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn ruler_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = lparam as *const CREATESTRUCTW;
        if !cs.is_null() {
            let state = (*cs).lpCreateParams as *mut RulerState;
            if !state.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
            }
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RulerState;
    if msg == WM_NCDESTROY {
        if !ptr.is_null() {
            let state = Box::from_raw(ptr);
            if !state.font.is_null() {
                DeleteObject(state.font as HGDIOBJ);
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        }
        return 0;
    }
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_ERASEBKGND => 1,
        WM_SIZE => {
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_PAINT => {
            paint_ruler(hwnd, state);
            0
        }
        WM_SETCURSOR => {
            let hit = (lparam & 0xFFFF) as u32;
            if hit == HTCLIENT || state.drag.is_some() {
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                ScreenToClient(hwnd, &mut pt);
                let mut rc: RECT = zeroed();
                GetClientRect(hwnd, &mut rc);
                if state.drag.is_some()
                    || hit_marker(state, rc.right, rc.bottom, pt.x, pt.y).is_some()
                {
                    SetCursor(LoadCursorW(null_mut(), IDC_SIZEWE));
                    return 1;
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as u16 as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32;
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            if let Some(marker) = hit_marker(state, rc.right, rc.bottom, x, y) {
                state.drag = Some(marker);
                SetCapture(hwnd);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            let x = (lparam & 0xFFFF) as u16 as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32;
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            if let Some(marker) = hit_marker(state, rc.right, rc.bottom, x, y) {
                let mut next = state.metrics;
                match marker {
                    Marker::FirstLine => next.first_line_indent = 0,
                    Marker::Left => next.left_indent = 0,
                    Marker::Right => next.right_indent = 0,
                }
                let next = sanitize_metrics(next);
                if next != state.metrics {
                    state.metrics = next;
                    InvalidateRect(hwnd, null(), 0);
                    notify_parent(hwnd, state);
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            if let Some(marker) = state.drag {
                let x = (lparam & 0xFFFF) as u16 as i16 as i32;
                let mut rc: RECT = zeroed();
                GetClientRect(hwnd, &mut rc);
                if drag_to_twips(state, marker, x, rc.right) {
                    InvalidateRect(hwnd, null(), 0);
                    notify_parent(hwnd, state);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if state.drag.take().is_some() {
                ReleaseCapture();
                InvalidateRect(hwnd, null(), 0);
                notify_parent(hwnd, state);
            }
            0
        }
        WM_CAPTURECHANGED => {
            if state.drag.take().is_some() {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_CANCELMODE => {
            if state.drag.take().is_some() {
                ReleaseCapture();
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_DPICHANGED => {
            let dpi = (((wparam >> 16) & 0xFFFF) as u32).max(96);
            if state.dpi != dpi {
                state.dpi = dpi;
                if !state.font.is_null() {
                    DeleteObject(state.font as HGDIOBJ);
                }
                state.font = create_ruler_font(dpi);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
