//! Pure helper functions for Padrs.
//!
//! This module has no Windows API dependencies so its logic can be tested
//! without creating a window. The main application can include it with
//! `mod core;`.

/// Saved normal window placement, matching `%LOCALAPPDATA%\Padrs\window.txt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSetting {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

/// Document format used by Padrs.
///
/// Save As chooses rich text unless the file name ends in `.txt`. Opening uses
/// the extension first: `.rtf` is rich text, `.txt` is plain text, and any
/// other extension is treated as RTF when the data starts with `{\rtf`.
/// `DocKind::for_path` returns the save/default rule, while
/// `DocKind::for_open` also handles the content check for unknown extensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocKind {
    Rtf,
    Text,
}

impl DocKind {
    /// Return `Text` for a case-insensitive `.txt` extension, otherwise `Rtf`.
    pub fn for_path(path: &str) -> DocKind {
        match path_extension(path) {
            Some(ext) if ext.eq_ignore_ascii_case("txt") => DocKind::Text,
            _ => DocKind::Rtf,
        }
    }

    /// Match the open behavior in the app:
    /// `.rtf` -> RTF, `.txt` -> text, unknown extension -> sniff `{\rtf`.
    pub fn for_open(path: &str, bytes: &[u8]) -> DocKind {
        match path_extension(path) {
            Some(ext) if ext.eq_ignore_ascii_case("rtf") => DocKind::Rtf,
            Some(ext) if ext.eq_ignore_ascii_case("txt") => DocKind::Text,
            _ => {
                if bytes.starts_with(b"{\\rtf") {
                    DocKind::Rtf
                } else {
                    DocKind::Text
                }
            }
        }
    }

    pub fn is_rtf(self) -> bool {
        matches!(self, DocKind::Rtf)
    }
}

/// Return the extension after the last `.` in the final path component.
/// A leading dot with no other dot (for example `.txt`) is treated as no
/// extension, matching `std::path::Path::extension`.
fn path_extension(path: &str) -> Option<&str> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let dot = name.rfind('.')?;
    if dot == 0 || dot + 1 == name.len() {
        return None;
    }
    Some(&name[dot + 1..])
}

/// Return true when a saved window rectangle is valid and at least 120x60 px
/// of it lies inside the monitor work area.
///
/// This mirrors the check in `load_window_position`: minimum saved size is
/// 320x200 px, and the window must show at least 120x60 px on a screen.
#[allow(clippy::too_many_arguments)]
pub fn rect_visible_on_work_area(
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    work_left: i32,
    work_top: i32,
    work_right: i32,
    work_bottom: i32,
) -> bool {
    if width < 320 || height < 200 {
        return false;
    }
    let right = left.saturating_add(width);
    let bottom = top.saturating_add(height);
    let visible_w = right.min(work_right).saturating_sub(left.max(work_left));
    let visible_h = bottom.min(work_bottom).saturating_sub(top.max(work_top));
    visible_w >= 120 && visible_h >= 60
}

/// Parse `x y width height maximized` from `window.txt`.
///
/// Whitespace between fields and a trailing newline are accepted. The
/// maximized field may be omitted, which means `false`, or it must be `0` or
/// `1`. Missing fields, extra fields, non-numeric fields, and sizes below
/// 320x200 are rejected.
pub fn parse_window_setting(text: &str) -> Option<WindowSetting> {
    let mut parts = text.split_whitespace();
    let x: i32 = parts.next()?.parse().ok()?;
    let y: i32 = parts.next()?.parse().ok()?;
    let width: i32 = parts.next()?.parse().ok()?;
    let height: i32 = parts.next()?.parse().ok()?;
    let maximized = match parts.next() {
        None => false,
        Some("0") => false,
        Some("1") => true,
        Some(_) => return None,
    };
    if parts.next().is_some() {
        return None;
    }
    if width < 320 || height < 200 {
        return None;
    }
    Some(WindowSetting {
        x,
        y,
        width,
        height,
        maximized,
    })
}

/// Format a window setting for `window.txt`, including the trailing newline.
pub fn format_window_setting(setting: &WindowSetting) -> String {
    format!(
        "{} {} {} {} {}\n",
        setting.x,
        setting.y,
        setting.width,
        setting.height,
        if setting.maximized { 1 } else { 0 }
    )
}

/// Decode text bytes from a plain-text file.
///
/// BOM handling matches the Windows implementation: UTF-8 BOM is removed,
/// UTF-16 LE and BE BOMs are decoded to UTF-16 code units (an odd trailing
/// byte is ignored), and BOM-less valid UTF-8 is kept as UTF-8. Invalid
/// non-UTF-8 bytes fall back to lossy Latin-1 (each byte becomes U+0000 to
/// U+00FF). The app's Windows build uses the system ANSI code page for that
/// last case instead.
pub fn decode_text_bytes(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    bytes.iter().map(|&byte| byte as char).collect()
}

/// Normalize the recent-files list after opening `new_path`.
///
/// The newest path goes to the front. Empty entries are dropped, duplicates
/// are removed case-insensitively while keeping the first spelling seen, and
/// the result is capped to `max` entries. If `max` is zero, the result is
/// empty. If `new_path` is empty, the current list is only cleaned up.
pub fn normalize_recent_files(current: &[String], new_path: &str, max: usize) -> Vec<String> {
    if max == 0 {
        return Vec::new();
    }
    let mut result: Vec<String> = Vec::new();
    if !new_path.is_empty() {
        result.push(new_path.to_string());
    }
    for path in current {
        if path.is_empty() || result.len() >= max {
            continue;
        }
        if !new_path.is_empty() && path.to_lowercase() == new_path.to_lowercase() {
            continue;
        }
        if result
            .iter()
            .any(|kept| kept.to_lowercase() == path.to_lowercase())
        {
            continue;
        }
        result.push(path.clone());
    }
    result.truncate(max);
    result
}

/// Format the status-bar position text `Ln X, Col Y`.
///
/// `line_index` is zero-based, matching RichEdit's line index. `line_start` is
/// the character position of the line start, or a negative value when the line
/// is unknown. `cp_min` is the zero-based caret character position.
pub fn format_line_col(line_index: usize, line_start: i32, cp_min: i32) -> String {
    let col = if line_start >= 0 {
        (cp_min as i64 - line_start as i64 + 1).max(1)
    } else {
        1
    };
    format!("Ln {}, Col {}", line_index.saturating_add(1), col)
}

/// Count words as runs of text separated by whitespace or an inline picture.
///
/// RichEdit uses U+FFFC (object replacement character) for embedded pictures,
/// so it counts as a separator and not as a word.
pub fn count_words(text: &str) -> usize {
    text.split(|c: char| c.is_whitespace() || c == '\u{FFFC}')
        .filter(|word| !word.is_empty())
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visibility_accepts_fully_visible_window() {
        assert!(rect_visible_on_work_area(
            100, 100, 800, 600, 0, 0, 1920, 1040
        ));
    }

    #[test]
    fn visibility_accepts_minimum_visible_strip() {
        // 120 px of a 800 px wide window are on screen; 60 px of height.
        assert!(rect_visible_on_work_area(
            -680, -540, 800, 600, 0, 0, 1920, 1040
        ));
        assert!(rect_visible_on_work_area(
            1800, 980, 320, 200, 0, 0, 1920, 1040
        ));
    }

    #[test]
    fn visibility_rejects_too_small_saved_size() {
        assert!(!rect_visible_on_work_area(0, 0, 319, 200, 0, 0, 1920, 1040));
        assert!(!rect_visible_on_work_area(0, 0, 320, 199, 0, 0, 1920, 1040));
        assert!(!rect_visible_on_work_area(
            0, 0, -500, 600, 0, 0, 1920, 1040
        ));
    }

    #[test]
    fn visibility_rejects_window_off_screen_or_only_a_sliver() {
        assert!(!rect_visible_on_work_area(
            5000, 5000, 800, 600, 0, 0, 1920, 1040
        ));
        assert!(!rect_visible_on_work_area(
            -790, 100, 800, 600, 0, 0, 1920, 1040
        ));
        assert!(!rect_visible_on_work_area(
            100, -590, 800, 600, 0, 0, 1920, 1040
        ));
    }

    #[test]
    fn visibility_handles_extreme_numbers_without_overflow() {
        assert!(!rect_visible_on_work_area(
            i32::MAX,
            i32::MAX,
            i32::MAX,
            i32::MAX,
            0,
            0,
            1920,
            1040
        ));
        assert!(rect_visible_on_work_area(
            i32::MIN,
            i32::MIN,
            800,
            600,
            i32::MIN,
            i32::MIN,
            i32::MIN.saturating_add(1000),
            i32::MIN.saturating_add(1000)
        ));
        assert!(!rect_visible_on_work_area(
            0, 0, 800, 600, 100, 100, 100, 100
        ));
    }

    #[test]
    fn parse_window_setting_reads_valid_values() {
        assert_eq!(
            parse_window_setting("182 182 1120 780 0\n"),
            Some(WindowSetting {
                x: 182,
                y: 182,
                width: 1120,
                height: 780,
                maximized: false,
            })
        );
        assert_eq!(
            parse_window_setting(" -10\t20 320 200 1 "),
            Some(WindowSetting {
                x: -10,
                y: 20,
                width: 320,
                height: 200,
                maximized: true,
            })
        );
        assert_eq!(
            parse_window_setting("100 200 640 480"),
            Some(WindowSetting {
                x: 100,
                y: 200,
                width: 640,
                height: 480,
                maximized: false,
            })
        );
    }

    #[test]
    fn parse_window_setting_rejects_bad_values() {
        assert_eq!(parse_window_setting(""), None);
        assert_eq!(parse_window_setting("1 2 3"), None);
        assert_eq!(parse_window_setting("a 2 640 480 0"), None);
        assert_eq!(parse_window_setting("0 0 319 480 0"), None);
        assert_eq!(parse_window_setting("0 0 640 199 0"), None);
        assert_eq!(parse_window_setting("0 0 640 480 yes"), None);
        assert_eq!(parse_window_setting("0 0 640 480 2"), None);
        assert_eq!(parse_window_setting("0 0 640 480 0 extra"), None);
    }

    #[test]
    fn formatted_window_setting_round_trips() {
        let setting = WindowSetting {
            x: -5,
            y: 42,
            width: 1024,
            height: 720,
            maximized: true,
        };
        let text = format_window_setting(&setting);
        assert_eq!(text, "-5 42 1024 720 1\n");
        assert_eq!(parse_window_setting(&text), Some(setting));

        let restored = WindowSetting {
            x: 10,
            y: 20,
            width: 800,
            height: 600,
            maximized: false,
        };
        assert_eq!(
            parse_window_setting(&format_window_setting(&restored)),
            Some(restored)
        );
    }

    #[test]
    fn doc_kind_uses_case_insensitive_txt_extension() {
        assert_eq!(DocKind::for_path("notes.txt"), DocKind::Text);
        assert_eq!(DocKind::for_path("C:\\Users\\me\\NOTES.TXT"), DocKind::Text);
        assert_eq!(DocKind::for_path("C:/Users/me/notes.Txt"), DocKind::Text);
        assert_eq!(DocKind::for_path("notes.rtf"), DocKind::Rtf);
        assert_eq!(DocKind::for_path("notes.rtf.txt"), DocKind::Text);
        assert_eq!(DocKind::for_path("notes"), DocKind::Rtf);
        assert_eq!(DocKind::for_path("notes.md"), DocKind::Rtf);
        assert_eq!(DocKind::for_path("folder.txt\\notes"), DocKind::Rtf);
        assert_eq!(DocKind::for_path(".txt"), DocKind::Rtf);
        assert!(!DocKind::Text.is_rtf());
        assert!(DocKind::Rtf.is_rtf());
    }

    #[test]
    fn doc_kind_for_open_matches_app_rules() {
        assert_eq!(DocKind::for_open("notes.rtf", b"plain"), DocKind::Rtf);
        assert_eq!(DocKind::for_open("NOTES.TXT", b"{\\rtf1"), DocKind::Text);
        assert_eq!(
            DocKind::for_open("notes.dat", b"{\\rtf1 hello"),
            DocKind::Rtf
        );
        assert_eq!(DocKind::for_open("notes.dat", b"hello"), DocKind::Text);
        assert_eq!(DocKind::for_open("notes", b"{\\rtf"), DocKind::Rtf);
    }

    #[test]
    fn decode_text_handles_boms_and_utf8() {
        assert_eq!(decode_text_bytes(b""), "");
        assert_eq!(decode_text_bytes(b"hello"), "hello");
        assert_eq!(decode_text_bytes("caf\u{00E9}".as_bytes()), "caf\u{00E9}");
        assert_eq!(decode_text_bytes(&[0xEF, 0xBB, 0xBF, b'h', b'i']), "hi");
        assert_eq!(decode_text_bytes(&[0xEF, 0xBB, 0xBF]), "");
        assert_eq!(decode_text_bytes(&[0xEF, 0xBB, 0xBF, 0xFF]), "\u{FFFD}");
    }

    #[test]
    fn decode_text_handles_utf16_le_and_be() {
        let le = [0xFF, 0xFE, b'H', 0x00, b'i', 0x00, 0xE9, 0x00];
        assert_eq!(decode_text_bytes(&le), "Hi\u{00E9}");
        let be = [0xFE, 0xFF, 0x00, b'H', 0x00, b'i', 0x00, 0xE9];
        assert_eq!(decode_text_bytes(&be), "Hi\u{00E9}");
        assert_eq!(decode_text_bytes(&[0xFF, 0xFE]), "");
        assert_eq!(decode_text_bytes(&[0xFF, 0xFE, b'A', 0x00, b'B']), "A");
        // Invalid lone surrogate becomes the replacement character.
        assert_eq!(decode_text_bytes(&[0xFF, 0xFE, 0x00, 0xD8]), "\u{FFFD}");
    }

    #[test]
    fn decode_text_falls_back_to_latin1() {
        assert_eq!(decode_text_bytes(&[0xE9]), "\u{00E9}");
        assert_eq!(decode_text_bytes(&[0x41, 0xFF, 0x42]), "A\u{00FF}B");
    }

    #[test]
    fn recent_files_move_to_front_and_dedupe() {
        let current = vec![
            "C:\\Docs\\one.txt".to_string(),
            "C:\\Docs\\TWO.rtf".to_string(),
            "C:\\Docs\\one.TXT".to_string(),
        ];
        assert_eq!(
            normalize_recent_files(&current, "c:\\docs\\two.rtf", 10),
            vec![
                "c:\\docs\\two.rtf".to_string(),
                "C:\\Docs\\one.txt".to_string()
            ]
        );
        assert_eq!(
            normalize_recent_files(&current, "C:\\Docs\\three.rtf", 10),
            vec![
                "C:\\Docs\\three.rtf".to_string(),
                "C:\\Docs\\one.txt".to_string(),
                "C:\\Docs\\TWO.rtf".to_string()
            ]
        );
    }

    #[test]
    fn recent_files_respect_limit_and_clean_empty_entries() {
        let current = vec![
            "".to_string(),
            "a".to_string(),
            "A".to_string(),
            "b".to_string(),
            "c".to_string(),
        ];
        assert_eq!(normalize_recent_files(&current, "d", 2), vec!["d", "a"]);
        assert_eq!(normalize_recent_files(&current, "b", 2), vec!["b", "a"]);
        assert_eq!(
            normalize_recent_files(&current, "x", 0),
            Vec::<String>::new()
        );
        assert_eq!(
            normalize_recent_files(&current, "", 10),
            vec!["a", "b", "c"]
        );
        assert_eq!(normalize_recent_files(&[], "first", 10), vec!["first"]);
    }

    #[test]
    fn word_count_handles_empty_and_whitespace() {
        assert_eq!(count_words(""), 0);
        assert_eq!(count_words("   \n\t  "), 0);
        assert_eq!(count_words("hello"), 1);
        assert_eq!(count_words("  one   two\nthree\tfour  "), 4);
        assert_eq!(count_words("one\u{00A0}two"), 2);
        assert_eq!(count_words("caf\u{00E9} d\u{00E9}j\u{00E0}"), 2);
        assert_eq!(count_words("a-b c.d"), 2);
    }

    #[test]
    fn word_count_treats_inline_pictures_as_separators() {
        assert_eq!(count_words("\u{FFFC}"), 0);
        assert_eq!(count_words("alpha\u{FFFC}beta"), 2);
        assert_eq!(count_words("one \u{FFFC} two"), 2);
        assert_eq!(count_words("text\u{FFFC}"), 1);
    }

    #[test]
    fn line_col_matches_status_bar_rules() {
        assert_eq!(format_line_col(0, 0, 0), "Ln 1, Col 1");
        assert_eq!(format_line_col(0, 0, 4), "Ln 1, Col 5");
        assert_eq!(format_line_col(2, 10, 12), "Ln 3, Col 3");
        assert_eq!(format_line_col(4, -1, 17), "Ln 5, Col 1");
        // Caret before line start is clamped to column 1.
        assert_eq!(format_line_col(1, 10, 5), "Ln 2, Col 1");
        assert_eq!(
            format_line_col(usize::MAX, 0, 0),
            format!("Ln {}, Col 1", usize::MAX)
        );
    }
}
