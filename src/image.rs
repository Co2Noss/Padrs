//! Insert a picture into the RichEdit document as standard RTF `\pict` data.

use crate::richedit::*;
use std::fs;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const MAX_IMAGE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_IMAGE_DIMENSION: u32 = 20000;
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ImageKind {
    Png,
    Jpeg,
    Bmp,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct ImageInfo {
    kind: ImageKind,
    width: u32,
    height: u32,
}

#[derive(Debug)]
struct PreparedImage {
    kind: ImageKind,
    payload: Vec<u8>,
    width: u32,
    height: u32,
}

fn be_u16(data: &[u8], at: usize) -> Option<u32> {
    let slice = data.get(at..at + 2)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]) as u32)
}

fn le_u16(data: &[u8], at: usize) -> Option<u32> {
    let slice = data.get(at..at + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]) as u32)
}

fn le_u32(data: &[u8], at: usize) -> Option<u32> {
    let slice = data.get(at..at + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn be_u32(data: &[u8], at: usize) -> Option<u32> {
    let slice = data.get(at..at + 4)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn is_jpeg_sof(marker: u8) -> bool {
    matches!(
        marker,
        0xC0 | 0xC1 | 0xC2 | 0xC3 | 0xC5 | 0xC6 | 0xC7 | 0xC9 | 0xCA | 0xCB | 0xCD | 0xCE | 0xCF
    )
}

fn parse_png(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() < 8 || !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let mut pos = 8usize;
    let mut dims: Option<(u32, u32)> = None;
    let mut saw_idat = false;
    let mut saw_iend = false;
    while pos.checked_add(12)? <= data.len() {
        let chunk_len = be_u32(data, pos)? as usize;
        let chunk_type = data.get(pos + 4..pos + 8)?;
        let data_start = pos.checked_add(8)?;
        let data_end = data_start.checked_add(chunk_len)?;
        let next = data_end.checked_add(4)?;
        if next > data.len() {
            return None;
        }
        if dims.is_none() {
            if chunk_type != b"IHDR" || chunk_len != 13 {
                return None;
            }
            let w = be_u32(data, data_start)?;
            let h = be_u32(data, data_start + 4)?;
            if w == 0 || h == 0 || w > MAX_IMAGE_DIMENSION || h > MAX_IMAGE_DIMENSION {
                return None;
            }
            dims = Some((w, h));
        } else if chunk_type == b"IDAT" {
            saw_idat = true;
        } else if chunk_type == b"IEND" {
            if chunk_len != 0 {
                return None;
            }
            saw_iend = true;
            break;
        }
        pos = next;
    }
    if !saw_idat || !saw_iend {
        return None;
    }
    dims
}

fn parse_jpeg(data: &[u8]) -> Option<(u32, u32)> {
    // JPEG streams start with the SOI marker FF D8.
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return None;
    }
    let mut pos = 2usize;
    let mut dims: Option<(u32, u32)> = None;
    let mut saw_sos = false;
    while pos < data.len() {
        if data[pos] != 0xFF {
            return None;
        }
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            return None;
        }
        let marker = data[pos];
        pos += 1;
        match marker {
            0xD9 => break,
            0xD8 | 0x01 | 0xD0..=0xD7 => continue,
            _ => {}
        }
        let seg_len = be_u16(data, pos)? as usize;
        if seg_len < 2 || pos.checked_add(seg_len)? > data.len() {
            return None;
        }
        if is_jpeg_sof(marker) {
            if seg_len < 8 {
                return None;
            }
            let precision = *data.get(pos + 2)?;
            if !matches!(precision, 8 | 12 | 16) {
                return None;
            }
            let h = be_u16(data, pos + 3)?;
            let w = be_u16(data, pos + 5)?;
            if w == 0 || h == 0 || w > MAX_IMAGE_DIMENSION || h > MAX_IMAGE_DIMENSION {
                return None;
            }
            dims = Some((w, h));
        } else if marker == 0xDA {
            // Start of scan. Compressed data follows until EOI.
            dims?;
            saw_sos = true;
            break;
        }
        pos += seg_len;
    }
    if !saw_sos {
        return None;
    }
    let mut end = data.len();
    while end > 0 && data[end - 1] == 0 {
        end -= 1;
    }
    if end < 2 || data[end - 2] != 0xFF || data[end - 1] != 0xD9 {
        return None;
    }
    dims
}

fn parse_bmp(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() < 26 || !data.starts_with(b"BM") {
        return None;
    }
    let file_size = le_u32(data, 2)? as usize;
    let pixel_offset = le_u32(data, 10)? as usize;
    let header_size = le_u32(data, 14)? as usize;
    if header_size < 40 || 14usize.checked_add(header_size)? > data.len() {
        return None;
    }
    if file_size != 0 && file_size > data.len() {
        return None;
    }
    if pixel_offset < 14usize.checked_add(header_size)? || pixel_offset > data.len() {
        return None;
    }
    let w = le_u32(data, 18)? as i32;
    let h = le_u32(data, 22)? as i32;
    if w <= 0 || h == 0 {
        return None;
    }
    let width = w as u32;
    let height = h.unsigned_abs();
    if width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return None;
    }
    let planes = le_u16(data, 26)?;
    let bpp = le_u16(data, 28)?;
    let compression = le_u32(data, 30)?;
    if planes != 1 || !matches!(bpp, 1 | 4 | 8 | 16 | 24 | 32) || compression > 3 {
        return None;
    }
    if compression == 0 {
        let row_bytes = (width as u64 * bpp as u64).div_ceil(32) * 4;
        let image_bytes = row_bytes.checked_mul(height as u64)?;
        let needed = (pixel_offset as u64).checked_add(image_bytes)?;
        if needed > data.len() as u64 {
            return None;
        }
    }
    Some((width, height))
}

fn detect_image(data: &[u8]) -> Option<ImageInfo> {
    if data.len() >= 8 && data.starts_with(b"\x89PNG\r\n\x1a\n") {
        let (width, height) = parse_png(data)?;
        return Some(ImageInfo {
            kind: ImageKind::Png,
            width,
            height,
        });
    }
    if data.len() >= 4 && data[0] == 0xFF && data[1] == 0xD8 {
        let (width, height) = parse_jpeg(data)?;
        return Some(ImageInfo {
            kind: ImageKind::Jpeg,
            width,
            height,
        });
    }
    if data.len() >= 2 && data.starts_with(b"BM") {
        let (width, height) = parse_bmp(data)?;
        return Some(ImageInfo {
            kind: ImageKind::Bmp,
            width,
            height,
        });
    }
    None
}

fn copy_image_bytes(kind: ImageKind, data: &[u8]) -> Option<Vec<u8>> {
    if kind == ImageKind::Bmp {
        // RTF \dibitmap expects the DIB (BITMAPINFOHEADER onward), without the
        // 14-byte BITMAPFILEHEADER.
        if data.len() <= 14 {
            return None;
        }
        let header_size = le_u32(data, 14)? as usize;
        if header_size < 40 || 14usize.checked_add(header_size)? > data.len() {
            return None;
        }
        return Some(data[14..].to_vec());
    }
    Some(data.to_vec())
}

fn check_size(name: &str, len: u64) -> Result<(), String> {
    if len == 0 {
        return Err(format!(
            "\"{}\" is empty. Choose a PNG, JPEG, or BMP image.",
            name
        ));
    }
    if len > MAX_IMAGE_BYTES {
        return Err(format!("\"{}\" is larger than 16 MB.", name));
    }
    Ok(())
}

fn prepare_image(name: &str, data: &[u8]) -> Result<PreparedImage, String> {
    check_size(name, data.len() as u64)?;
    let info = detect_image(data).ok_or_else(|| {
        format!(
            "\"{}\" is not a valid PNG, JPEG, or BMP image. The file may be damaged or incomplete.",
            name
        )
    })?;
    let payload = copy_image_bytes(info.kind, data)
        .ok_or_else(|| format!("\"{}\" is not a valid BMP image.", name))?;
    Ok(PreparedImage {
        kind: info.kind,
        payload,
        width: info.width,
        height: info.height,
    })
}

/// Keep the natural 96-DPI size unless the image is wider than the maximum
/// goal width. Wide images are scaled down with their aspect ratio kept.
/// Tiny images are never enlarged.
fn picture_goals(w: u32, h: u32) -> (u32, u32) {
    let natural_w = (w as i64 * TWIPS_PER_PIXEL_96).max(1);
    let natural_h = (h as i64 * TWIPS_PER_PIXEL_96).max(1);
    if natural_w <= MAX_GOAL_WIDTH_TWIPS {
        (natural_w as u32, natural_h as u32)
    } else {
        let goal_h = ((natural_h as f64 * MAX_GOAL_WIDTH_TWIPS as f64 / natural_w as f64).round()
            as i64)
            .max(1);
        (MAX_GOAL_WIDTH_TWIPS as u32, goal_h as u32)
    }
}

fn build_picture_rtf(kind: ImageKind, payload: &[u8], w: u32, h: u32) -> String {
    let (goal_w, goal_h) = picture_goals(w, h);
    let blip = match kind {
        ImageKind::Png => "\\pngblip",
        ImageKind::Jpeg => "\\jpegblip",
        ImageKind::Bmp => "\\dibitmap0",
    };
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(payload.len() * 2);
    for &byte in payload {
        hex.push(HEX[(byte >> 4) as usize] as char);
        hex.push(HEX[(byte & 0x0F) as usize] as char);
    }
    format!(
        "{{\\rtf1\\ansi{{\\pict{blip}\\picw{w}\\pich{h}\\picwgoal{goal_w}\\pichgoal{goal_h} {hex}}}}}"
    )
}

/// Caret position after RichEdit inserts content into `[cp_min, cp_max)`.
/// `before_len` and `after_len` are the document lengths before and after.
fn caret_after_insert(
    cp_min: i32,
    cp_max: i32,
    before_len: i32,
    after_len: i32,
    doc_after_len: i32,
) -> i32 {
    let selected = (cp_max - cp_min).max(0);
    let inserted = after_len - (before_len - selected);
    if inserted <= 0 {
        return cp_min.clamp(0, doc_after_len.max(0));
    }
    (cp_min + inserted).clamp(0, doc_after_len.max(0))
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
    let mut ofn: OPENFILENAMEW = zeroed();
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
    let path = PathBuf::from(&raw);
    let name = path
        .file_name()
        .map(|part| part.to_string_lossy().into_owned())
        .unwrap_or_else(|| raw.clone());
    let meta = fs::metadata(&path).map_err(|e| format!("Could not read \"{}\": {}", name, e))?;
    check_size(&name, meta.len())?;
    let data = fs::read(&path).map_err(|e| format!("Could not read \"{}\": {}", name, e))?;
    check_size(&name, data.len() as u64)?;
    let image = prepare_image(&name, &data)?;
    let rtf = build_picture_rtf(image.kind, &image.payload, image.width, image.height);

    let mut before_sel: CHARRANGE = zeroed();
    SendMessageW(edit, RE_EM_EXGETSEL, 0, &mut before_sel as *mut _ as LPARAM);
    let before_len = SendMessageW(edit, WM_GETTEXTLENGTH, 0, 0) as i32;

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
        return Err(format!(
            "Could not insert \"{}\": RichEdit rejected the image.",
            name
        ));
    }

    let after_len = SendMessageW(edit, WM_GETTEXTLENGTH, 0, 0) as i32;
    let mut after_sel: CHARRANGE = zeroed();
    SendMessageW(edit, RE_EM_EXGETSEL, 0, &mut after_sel as *mut _ as LPARAM);
    let caret = caret_after_insert(
        before_sel.cpMin,
        before_sel.cpMax,
        before_len,
        after_len,
        after_len,
    );
    if after_sel.cpMin != caret || after_sel.cpMax != caret {
        let mut range = CHARRANGE {
            cpMin: caret,
            cpMax: caret,
        };
        SendMessageW(edit, RE_EM_EXSETSEL, 0, &mut range as *mut _ as LPARAM);
    }
    SendMessageW(edit, RE_EM_SCROLLCARET, 0, 0);
    SendMessageW(edit, RE_EM_SETMODIFY, 1, 0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_bytes(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        out.extend_from_slice(&13u32.to_be_bytes());
        out.extend_from_slice(b"IHDR");
        out.extend_from_slice(&w.to_be_bytes());
        out.extend_from_slice(&h.to_be_bytes());
        out.extend_from_slice(&[8, 2, 0, 0, 0]);
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(b"IDAT");
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(b"IEND");
        out.extend_from_slice(&[0; 4]);
        out
    }

    fn jpeg_bytes(w: u16, h: u16) -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8];
        out.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 0x08]);
        out.extend_from_slice(&h.to_be_bytes());
        out.extend_from_slice(&w.to_be_bytes());
        out.extend_from_slice(&[0x01, 0x01, 0x11, 0x00]);
        out.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);
        out.extend_from_slice(&[0x12, 0x34]);
        out.extend_from_slice(&[0xFF, 0xD9]);
        out
    }

    fn bmp_bytes(w: u32, h: i32) -> Vec<u8> {
        let abs_h = h.unsigned_abs();
        let row = (w * 24).div_ceil(32) * 4;
        let pixels = row * abs_h;
        let file_size = 14 + 40 + pixels;
        let mut out = Vec::new();
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&file_size.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&54u32.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&(w as i32).to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&24u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&pixels.to_le_bytes());
        out.resize(54 + pixels as usize, 0x7F);
        out
    }

    #[test]
    fn detects_minimal_png_jpeg_and_bmp() {
        assert_eq!(
            detect_image(&png_bytes(2, 3)),
            Some(ImageInfo {
                kind: ImageKind::Png,
                width: 2,
                height: 3
            })
        );
        assert_eq!(
            detect_image(&jpeg_bytes(5, 4)),
            Some(ImageInfo {
                kind: ImageKind::Jpeg,
                width: 5,
                height: 4
            })
        );
        assert_eq!(
            detect_image(&bmp_bytes(2, 1)),
            Some(ImageInfo {
                kind: ImageKind::Bmp,
                width: 2,
                height: 1
            })
        );
        let top_down = bmp_bytes(2, -1);
        assert_eq!(
            detect_image(&top_down),
            Some(ImageInfo {
                kind: ImageKind::Bmp,
                width: 2,
                height: 1
            })
        );
    }

    #[test]
    fn rejects_bad_and_truncated_images() {
        assert_eq!(detect_image(&[]), None);
        assert_eq!(detect_image(b"not an image"), None);
        let png = png_bytes(2, 2);
        assert_eq!(detect_image(&png[..png.len() - 1]), None);
        assert_eq!(detect_image(&png[..20]), None);
        let bad_png = {
            let mut data = png.clone();
            data[12] = b'X';
            data
        };
        assert_eq!(detect_image(&bad_png), None);
        let zero_png = png_bytes(0, 2);
        assert_eq!(detect_image(&zero_png), None);

        let jpeg = jpeg_bytes(3, 3);
        assert_eq!(detect_image(&jpeg[..jpeg.len() - 2]), None);
        assert_eq!(detect_image(&jpeg[..10]), None);
        let mut no_soi = jpeg.clone();
        no_soi[0] = 0xD8;
        no_soi[1] = 0xFF;
        assert_eq!(detect_image(&no_soi), None);

        let bmp = bmp_bytes(2, 2);
        assert_eq!(detect_image(&bmp[..bmp.len() - 1]), None);
        assert_eq!(detect_image(&bmp[..40]), None);
        let mut old_bmp = bmp.clone();
        old_bmp[14..18].copy_from_slice(&12u32.to_le_bytes());
        assert_eq!(detect_image(&old_bmp), None);
        assert_eq!(copy_image_bytes(ImageKind::Bmp, &old_bmp), None);
    }

    #[test]
    fn bmp_payload_drops_bitmap_file_header() {
        let bmp = bmp_bytes(2, 1);
        let payload = copy_image_bytes(ImageKind::Bmp, &bmp).expect("bmp payload");
        assert_eq!(payload.len(), bmp.len() - 14);
        assert_eq!(le_u32(&payload, 0), Some(40));
        assert_eq!(le_u32(&payload, 4), Some(2));
        let png = png_bytes(1, 1);
        assert_eq!(copy_image_bytes(ImageKind::Png, &png), Some(png));
    }

    #[test]
    fn goals_keep_natural_size_and_never_upscale() {
        assert_eq!(picture_goals(100, 50), (1500, 750));
        assert_eq!(picture_goals(10, 10), (150, 150));
        assert_eq!(picture_goals(1, 1), (15, 15));
    }

    #[test]
    fn goals_scale_wide_images_with_aspect_ratio() {
        assert_eq!(picture_goals(1000, 500), (8640, 4320));
        assert_eq!(picture_goals(20000, 1), (8640, 1));
        let (w, h) = picture_goals(1200, 800);
        assert_eq!(w, 8640);
        assert_eq!(h, 5760);
        assert_eq!(picture_goals(576, 1), (8640, 15));
    }

    #[test]
    fn picture_rtf_uses_correct_blip_and_dimensions() {
        let png = build_picture_rtf(ImageKind::Png, &[0xAB, 0xCD], 2, 1);
        assert!(png.starts_with("{\\rtf1\\ansi{\\pict\\pngblip"));
        assert!(png.contains("\\picw2\\pich1\\picwgoal30\\pichgoal15 abcd}}"));
        assert!(png.ends_with(" abcd}}"));
        let jpeg = build_picture_rtf(ImageKind::Jpeg, &[0x00], 10, 20);
        assert!(jpeg.contains("\\pict\\jpegblip\\picw10\\pich20\\picwgoal150\\pichgoal300 00"));
        let bmp = build_picture_rtf(ImageKind::Bmp, &[0xFF], 1000, 500);
        assert!(bmp.contains("\\pict\\dibitmap0\\picw1000\\pich500\\picwgoal8640\\pichgoal4320 ff"));
    }

    #[test]
    fn prepare_image_reports_errors_with_file_name() {
        let empty = prepare_image("empty.png", &[]).expect_err("empty must fail");
        assert!(empty.contains("empty.png"));
        assert!(empty.contains("empty"));
        let bad = prepare_image("notes.txt", b"hello").expect_err("bad data must fail");
        assert!(bad.contains("notes.txt"));
        assert!(bad.contains("PNG, JPEG, or BMP"));
        let huge = check_size("big.png", MAX_IMAGE_BYTES + 1).expect_err("must fail");
        assert!(huge.contains("big.png"));
        assert!(huge.contains("16 MB"));
        assert!(check_size("ok.png", MAX_IMAGE_BYTES).is_ok());
        let prepared = prepare_image("ok.png", &png_bytes(2, 2)).expect("valid png");
        assert_eq!(prepared.kind, ImageKind::Png);
        assert_eq!((prepared.width, prepared.height), (2, 2));
    }

    #[test]
    fn caret_lands_after_inserted_picture_and_replaced_selection() {
        // Insert one object character at a collapsed caret.
        assert_eq!(caret_after_insert(10, 10, 20, 21, 21), 11);
        // Replace 4 selected characters with one object character.
        assert_eq!(caret_after_insert(10, 14, 20, 17, 17), 11);
        // If RichEdit adds an object plus a paragraph break, go after both.
        assert_eq!(caret_after_insert(10, 14, 20, 18, 18), 12);
        // Empty insertion keeps the caret at the original start.
        assert_eq!(caret_after_insert(10, 10, 20, 20, 20), 10);
        // Out-of-range values clamp safely.
        assert_eq!(caret_after_insert(-5, -5, 0, 0, 0), 0);
    }
}
