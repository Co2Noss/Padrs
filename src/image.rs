//! Insert a picture into the RichEdit document as standard RTF `\pict` data.

use crate::richedit::*;
use std::fmt::Write as FmtWrite;
use std::fs;
use std::mem::size_of;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const MAX_IMAGE_BYTES: u64 = 16 * 1024 * 1024;
const TWIPS_PER_PIXEL_96: i64 = 15;
const MAX_GOAL_WIDTH_TWIPS: i64 = 8640;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_slice(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

fn filter_string(pairs: &[(&str, &str)]) -> Vec<u16> {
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum ImageKind {
    Png,
    Jpeg,
    Bmp,
}

fn be_u16(data: &[u8], at: usize) -> Option<u32> {
    let slice = data.get(at..at + 2)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]) as u32)
}

fn le_u32(data: &[u8], at: usize) -> Option<u32> {
    let slice = data.get(at..at + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn be_u32(data: &[u8], at: usize) -> Option<u32> {
    let slice = data.get(at..at + 4)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn detect_image(data: &[u8]) -> Option<(ImageKind, u32, u32)> {
    if data.len() >= 24 && data.starts_with(b"\x89PNG\r\n\x1a\n") {
        let w = be_u32(data, 16)?;
        let h = be_u32(data, 20)?;
        if w > 0 && h > 0 && w <= 20000 && h <= 20000 {
            return Some((ImageKind::Png, w, h));
        }
        return None;
    }
    if data.len() >= 4 && data[0] == 0xD8 && data[1] == 0xFF {
        let mut pos = 2usize;
        while pos + 4 <= data.len() {
            if data[pos] != 0xFF {
                pos += 1;
                continue;
            }
            let marker = data[pos + 1];
            pos += 2;
            if marker == 0xFF {
                pos -= 1;
                continue;
            }
            if marker == 0xD8 || marker == 0xD9 || (0xD0..=0xD7).contains(&marker) {
                continue;
            }
            let seg_len = be_u16(data, pos)? as usize;
            if seg_len < 2 {
                break;
            }
            let is_sof = matches!(
                marker,
                0xC0 | 0xC1
                    | 0xC2
                    | 0xC3
                    | 0xC5
                    | 0xC6
                    | 0xC7
                    | 0xC9
                    | 0xCA
                    | 0xCB
                    | 0xCD
                    | 0xCE
                    | 0xCF
            );
            if is_sof && pos + 7 <= data.len() {
                let h = be_u16(data, pos + 3)?;
                let w = be_u16(data, pos + 5)?;
                if w > 0 && h > 0 && w <= 20000 && h <= 20000 {
                    return Some((ImageKind::Jpeg, w, h));
                }
                return None;
            }
            pos = pos.checked_add(seg_len)?;
        }
        return None;
    }
    if data.len() >= 26 && data.starts_with(b"BM") {
        let header_size = le_u32(data, 14)?;
        if header_size < 40 || data.len() < 14 + header_size as usize {
            return None;
        }
        let w = le_u32(data, 18)? as i32;
        let h = le_u32(data, 22)? as i32;
        if w > 0 && h != 0 {
            let abs_h = h.unsigned_abs();
            if w <= 20000 && abs_h <= 20000 {
                return Some((ImageKind::Bmp, w as u32, abs_h));
            }
        }
        return None;
    }
    None
}

unsafe fn copy_image_bytes(kind: ImageKind, data: &[u8]) -> Option<Vec<u8>> {
    if kind == ImageKind::Bmp {
        // RTF \dibitmap expects the DIB (BITMAPINFOHEADER onward), without the
        // 14-byte BITMAPFILEHEADER.
        if data.len() <= 14 {
            return None;
        }
        let header_size = le_u32(data, 14)? as usize;
        if header_size < 40 || 14 + header_size > data.len() {
            return None;
        }
        return Some(data[14..].to_vec());
    }
    Some(data.to_vec())
}

fn build_picture_rtf(kind: ImageKind, payload: &[u8], w: u32, h: u32) -> String {
    let natural_w = (w as i64) * TWIPS_PER_PIXEL_96;
    let natural_h = (h as i64) * TWIPS_PER_PIXEL_96;
    let goal_w = natural_w.clamp(180, MAX_GOAL_WIDTH_TWIPS);
    let goal_h = if natural_w > 0 {
        ((natural_h as f64 * goal_w as f64 / natural_w as f64).round() as i64).max(1)
    } else {
        natural_h.max(1)
    };
    let blip = match kind {
        ImageKind::Png => "\\pngblip",
        ImageKind::Jpeg => "\\jpegblip",
        ImageKind::Bmp => "\\dibitmap0",
    };
    let mut hex = String::with_capacity(payload.len() * 2);
    for byte in payload {
        let _ = write!(&mut hex, "{:02x}", byte);
    }
    format!(
        "{{\\rtf1\\ansi{{\\pict{blip}\\picw{w}\\pich{h}\\picwgoal{goal_w}\\pichgoal{goal_h} {hex}}}}}"
    )
}

struct RtfReader<'a> {
    data: &'a [u8],
    pos: usize,
}

unsafe extern "system" fn stream_in_callback(
    cookie: usize,
    pb_buff: *mut u8,
    cb: i32,
    pcb: *mut i32,
) -> u32 {
    let reader = &mut *(cookie as *mut RtfReader);
    if cb < 0 || pb_buff.is_null() {
        if !pcb.is_null() {
            *pcb = 0;
        }
        return 0;
    }
    let remaining = reader.data.len().saturating_sub(reader.pos);
    let n = remaining.min(cb as usize);
    if n > 0 {
        std::ptr::copy_nonoverlapping(reader.data.as_ptr().add(reader.pos), pb_buff, n);
        reader.pos += n;
    }
    if !pcb.is_null() {
        *pcb = n as i32;
    }
    0
}

/// Show an Open dialog and insert the chosen image at the caret.
///
/// Supported formats: PNG, JPEG, and BMP. The image is streamed into the
/// document as standard RTF `\pict` data so RichEdit can render and save it.
pub unsafe fn insert_picture_dialog(
    parent: HWND,
    edit: HWND,
    hinst: HINSTANCE,
) -> Result<(), String> {
    let mut file_buf = vec![0u16; 32768];
    let filter = filter_string(&[
        (
            "Images (*.png;*.jpg;*.jpeg;*.bmp)",
            "*.png;*.jpg;*.jpeg;*.bmp",
        ),
        ("PNG (*.png)", "*.png"),
        ("JPEG (*.jpg;*.jpeg)", "*.jpg;*.jpeg"),
        ("Bitmap (*.bmp)", "*.bmp"),
        ("All Files (*.*)", "*.*"),
    ]);
    let title = wide("Insert Picture");
    let mut ofn: OPENFILENAMEW = std::mem::zeroed();
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = parent;
    ofn.hInstance = hinst;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags =
        OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
    if GetOpenFileNameW(&mut ofn) == 0 {
        return Ok(());
    }
    let raw = wide_slice(&file_buf);
    if raw.is_empty() {
        return Ok(());
    }
    let path = std::path::PathBuf::from(raw);
    let meta = fs::metadata(&path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_IMAGE_BYTES {
        return Err("The image is larger than 16 MB.".to_string());
    }
    let data = fs::read(&path).map_err(|e| e.to_string())?;
    let Some((kind, w, h)) = detect_image(&data) else {
        return Err("Unsupported or invalid image. Choose a PNG, JPEG, or BMP image.".to_string());
    };
    let Some(payload) = copy_image_bytes(kind, &data) else {
        return Err("The bitmap image could not be read.".to_string());
    };
    let rtf = build_picture_rtf(kind, &payload, w, h);

    let mut reader = RtfReader {
        data: rtf.as_bytes(),
        pos: 0,
    };
    let mut es = EDITSTREAM {
        dwCookie: &mut reader as *mut _ as usize,
        dwError: 0,
        pfnCallback: Some(stream_in_callback),
    };
    let flags = RE_SF_RTF | RE_SFF_SELECTION;
    let inserted = SendMessageW(
        edit,
        RE_EM_STREAMIN,
        flags as WPARAM,
        &mut es as *mut _ as LPARAM,
    );
    if es.dwError != 0 || inserted <= 0 {
        return Err("RichEdit could not insert the image.".to_string());
    }
    SendMessageW(edit, RE_EM_SETMODIFY, 1, 0);
    Ok(())
}
