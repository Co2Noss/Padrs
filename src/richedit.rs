//! RichEdit definitions that are not included in windows-sys 0.59.
//! Values come from the Windows SDK RichEdit.h header.

#![allow(dead_code, non_snake_case, clippy::upper_case_acronyms)]

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::HDC;

pub const RE_WM_USER: u32 = 0x0400;

pub const RE_EM_SETSEL: u32 = 0x00B1;
pub const RE_EM_REPLACESEL: u32 = 0x00C2;
pub const RE_EM_UNDO: u32 = 0x00C7;
pub const RE_EM_GETMODIFY: u32 = 0x00B8;
pub const RE_EM_SETMODIFY: u32 = 0x00B9;
pub const RE_EM_LINEINDEX: u32 = 0x00BB;
pub const RE_EM_EMPTYUNDOBUFFER: u32 = 0x00CD;

pub const RE_EM_SCROLLCARET: u32 = RE_WM_USER + 49;
pub const RE_EM_EXGETSEL: u32 = RE_WM_USER + 52;
pub const RE_EM_EXLIMITTEXT: u32 = RE_WM_USER + 53;
pub const RE_EM_EXLINEFROMCHAR: u32 = RE_WM_USER + 54;
pub const RE_EM_EXSETSEL: u32 = RE_WM_USER + 55;
pub const RE_EM_FORMATRANGE: u32 = RE_WM_USER + 57;
pub const RE_EM_GETCHARFORMAT: u32 = RE_WM_USER + 58;
pub const RE_EM_GETPARAFORMAT: u32 = RE_WM_USER + 61;
pub const RE_EM_SETCHARFORMAT: u32 = RE_WM_USER + 68;
pub const RE_EM_SETEVENTMASK: u32 = RE_WM_USER + 69;
pub const RE_EM_SETPARAFORMAT: u32 = RE_WM_USER + 71;
pub const RE_EM_SETTARGETDEVICE: u32 = RE_WM_USER + 72;
pub const RE_EM_STREAMIN: u32 = RE_WM_USER + 73;
pub const RE_EM_STREAMOUT: u32 = RE_WM_USER + 74;
pub const RE_EM_GETTEXTRANGE: u32 = RE_WM_USER + 75;
pub const RE_EM_SETUNDOLIMIT: u32 = RE_WM_USER + 82;
pub const RE_EM_REDO: u32 = RE_WM_USER + 84;
pub const RE_EM_FINDTEXTEXW: u32 = RE_WM_USER + 124;
pub const RE_EM_GETZOOM: u32 = RE_WM_USER + 224;
pub const RE_EM_SETZOOM: u32 = RE_WM_USER + 225;

pub const RE_EN_CHANGE: u32 = 0x0300;
pub const RE_EN_SELCHANGE: u32 = 0x0702;
pub const RE_ENM_CHANGE: u32 = 0x00000001;
pub const RE_ENM_SELCHANGE: u32 = 0x00080000;

pub const RE_SF_TEXT: u32 = 0x0001;
pub const RE_SF_RTF: u32 = 0x0002;
pub const RE_SF_UNICODE: u32 = 0x0010;
pub const RE_SFF_SELECTION: u32 = 0x8000;

pub const RE_SCF_DEFAULT: usize = 0x0000;
pub const RE_SCF_SELECTION: usize = 0x0001;
pub const RE_SCF_ALL: usize = 0x0004;

pub const RE_CFM_BOLD: u32 = 0x00000001;
pub const RE_CFM_ITALIC: u32 = 0x00000002;
pub const RE_CFM_UNDERLINE: u32 = 0x00000004;
pub const RE_CFM_STRIKEOUT: u32 = 0x00000008;
pub const RE_CFM_SIZE: u32 = 0x80000000;
pub const RE_CFM_COLOR: u32 = 0x40000000;
pub const RE_CFM_FACE: u32 = 0x20000000;
pub const RE_CFM_CHARSET: u32 = 0x08000000;
pub const RE_CFM_WEIGHT: u32 = 0x00400000;

pub const RE_CFE_BOLD: u32 = 0x00000001;
pub const RE_CFE_ITALIC: u32 = 0x00000002;
pub const RE_CFE_UNDERLINE: u32 = 0x00000004;
pub const RE_CFE_STRIKEOUT: u32 = 0x00000008;
pub const RE_CFE_AUTOCOLOR: u32 = 0x40000000;

pub const RE_PFM_STARTINDENT: u32 = 0x00000001;
pub const RE_PFM_RIGHTINDENT: u32 = 0x00000002;
pub const RE_PFM_OFFSET: u32 = 0x00000004;
pub const RE_PFM_ALIGNMENT: u32 = 0x00000008;
pub const RE_PFM_NUMBERING: u32 = 0x00000020;
pub const RE_PFM_OFFSETINDENT: u32 = 0x80000000;

pub const RE_PFA_LEFT: u16 = 1;
pub const RE_PFA_RIGHT: u16 = 2;
pub const RE_PFA_CENTER: u16 = 3;
pub const RE_PFN_BULLET: u16 = 1;

pub const RE_SPF_SETDEFAULT: usize = 0x0004;

pub const RE_FR_DOWN: u32 = 0x0001;
pub const RE_FR_MATCHCASE: u32 = 0x0004;

pub type EditStreamCallback = Option<
    unsafe extern "system" fn(dwCookie: usize, pbBuff: *mut u8, cb: i32, pcb: *mut i32) -> u32,
>;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CHARRANGE {
    pub cpMin: i32,
    pub cpMax: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CHARFORMAT2W {
    pub cbSize: u32,
    pub dwMask: u32,
    pub dwEffects: u32,
    pub yHeight: i32,
    pub yOffset: i32,
    pub crTextColor: u32,
    pub bCharSet: u8,
    pub bPitchAndFamily: u8,
    pub szFaceName: [u16; 32],
    pub wWeight: u16,
    pub sSpacing: i16,
    pub crBackColor: u32,
    pub lcid: u32,
    pub dwReserved: u32,
    pub sStyle: i16,
    pub wKerning: u16,
    pub bUnderlineType: u8,
    pub bAnimation: u8,
    pub bRevAuthor: u8,
    pub bUnderlineColor: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PARAFORMAT2 {
    pub cbSize: u32,
    pub dwMask: u32,
    pub wNumbering: u16,
    pub wReserved: u16,
    pub dxStartIndent: i32,
    pub dxRightIndent: i32,
    pub dxOffset: i32,
    pub wAlignment: u16,
    pub cTabCount: i16,
    pub rgxTabs: [i32; 32],
    pub dySpaceBefore: i32,
    pub dySpaceAfter: i32,
    pub dyLineSpacing: i32,
    pub sStyle: i16,
    pub bLineSpacingRule: u8,
    pub bOutlineLevel: u8,
    pub wShadingWeight: u16,
    pub wShadingStyle: u16,
    pub wNumberingStart: u16,
    pub wNumberingStyle: u16,
    pub wNumberingTab: u16,
    pub wBorderSpace: u16,
    pub wBorderWidth: u16,
    pub wBorders: u16,
}

// RichEdit.h is wrapped in pshpack4.h. On x64 this places pfnCallback at
// offset 12 (not 16), so the packed layout is required here.
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct EDITSTREAM {
    pub dwCookie: usize,
    pub dwError: u32,
    pub pfnCallback: EditStreamCallback,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FINDTEXTEXW {
    pub chrg: CHARRANGE,
    pub lpstrText: *const u16,
    pub chrgText: CHARRANGE,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FORMATRANGE {
    pub hdc: HDC,
    pub hdcTarget: HDC,
    pub rc: RECT,
    pub rcPage: RECT,
    pub chrg: CHARRANGE,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TEXTRANGEW {
    pub chrg: CHARRANGE,
    pub lpstrText: *mut u16,
}
