<p align="center">
  <img src="assets/padrs-logo.png" alt="Padrs logo" width="160">
</p>

<h1 align="center">Padrs</h1>

<p align="center"><strong>Crisp, crate-friendly, and directly ties a notepad to Rust.</strong></p>

<p align="center">
  <img alt="Rust 2021" src="https://img.shields.io/badge/Rust-2021-orange">
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-blue">
  <img alt="Win32 and RichEdit" src="https://img.shields.io/badge/UI-Win32%20%2B%20RichEdit%204.1-2b3642">
  <img alt="No telemetry" src="https://img.shields.io/badge/telemetry-none-success">
</p>

Padrs is a small, native rich text editor for Windows. It uses the Windows RichEdit control and a classic WordPad-style ribbon, packaged as one portable executable with no installer, ads, or telemetry.

## Why the name Padrs?

Padrs joins **pad** (notepad) with **Rust** and the language's crate culture. It is a pad for Windows, written in Rust, with no web view or extra runtime to carry around.

## ✨ Features

### Classic WordPad-style ribbon

- Blue tab strip with **File**, **Home**, and **View**.
- **Home** groups:
  - **Clipboard:** Paste, Cut, Copy.
  - **Font:** font family, size, bold, italic, underline, strikethrough, color, and the Font dialog.
  - **Paragraph:** bullets and left, center, or right alignment.
  - **Insert:** Date and time.
  - **Editing:** Find, Replace, and Select all.
- **View** tab: Word Wrap toggle and 100%, 125%, and 150% zoom.
- **File** menu: New, Open, Save, Save As, Print, About, and Exit.
- Help button in the top-right corner opens the About box.

### Rich text editing

- Opens and saves Rich Text Format (`.rtf`) and plain text (`.txt`).
- Keeps formatting when saving and opening RTF files.
- Character formatting: font, size, bold, italic, underline, strikethrough, and color.
- Paragraph formatting: bullets and left, center, or right alignment.
- Find and Replace with match case, Replace and Replace All, and Find Next.
- Insert date and time.
- Undo and redo, cut, copy, paste, clear, and select all.
- Print through the Windows print dialog.

### Desktop behavior

- Remembers the last window position, size, and maximized state in `%LOCALAPPDATA%\Padrs\window.txt`.
- Checks the saved position against connected monitors. If the old screen is gone, the window opens on a visible screen instead.
- Opens a file passed on the command line.
- Accepts files dropped onto the window.
- DPI-aware and runs as a standard user. No Administrator rights are needed.

### Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New document |
| `Ctrl+O` | Open |
| `Ctrl+S` | Save |
| `Ctrl+Shift+S` | Save As |
| `Ctrl+P` | Print |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo |
| `Ctrl+X` / `Ctrl+C` / `Ctrl+V` | Cut / Copy / Paste |
| `Ctrl+A` | Select all |
| `Ctrl+F` | Find |
| `Ctrl+H` | Replace |
| `F3` | Find next |
| `Ctrl+B` / `Ctrl+I` / `Ctrl+U` | Bold / Italic / Underline |
| `Ctrl+L` / `Ctrl+E` / `Ctrl+R` | Left / Center / Right align |

## 📦 Build and run

```powershell
git clone https://github.com/Co2Noss/Padrs.git
cd Padrs
cargo build --release
.\target\release\padrs.exe
```

For development, run `cargo run`. Release builds use the Windows GUI subsystem, so no console window appears. Debug builds keep a console for panic output.

### Requirements

- Windows 10 or Windows 11 (x64).
- Rust stable with the MSVC toolchain.
- Windows SDK `rc.exe` at build time. `build.rs` uses it to compile the icon resource; it searches `RC`, `WindowsSdkVerBinPath`, `WindowsSdkDir`, and the default Windows Kits folders.
- `Msftedit.dll`, the Windows RichEdit control, is part of Windows and needs no extra install.

The release profile uses `opt-level = "s"`, LTO, symbol stripping, and `panic = "abort"`. The result is one small `padrs.exe` that you can copy anywhere.

## 📝 File formats

| Format | Extension | Notes |
| --- | --- | --- |
| Rich Text Format | `.rtf` | Default. Keeps character and paragraph formatting. |
| Plain text | `.txt` | Text only. |

Padrs uses RTF for rich text. It does not read or write `.docx` files.

## 🗂️ Project structure

```text
Cargo.toml, Cargo.lock     Package metadata and locked dependencies
build.rs                   Compiles the icon with rc.exe and embeds the manifest
app.manifest               Common Controls v6 and DPI awareness
assets/padrs-logo.png      Reenvisioned Padrs mark
assets/padrs.ico           Multi-size Windows icon (16 to 256 px)
src/main.rs                Entry point, Win32 UI, ribbon, dialogs, file and print logic
src/richedit.rs            RichEdit 4.1 constants and structures
```

## 🔐 Privacy and security

- No network code, no telemetry, no ads, and no background service.
- Padrs reads and writes only the document files you choose and its own window setting in `%LOCALAPPDATA%\Padrs\window.txt`.
- The manifest requests `asInvoker`, so Padrs runs with standard user rights.

## ⚠️ Limitations

- Windows only.
- Rich text means RTF, not DOCX.
- Pictures, embedded objects, and other advanced WordPad features are not included.
- The current UI is a focused subset of classic WordPad, not a complete clone.

## 🧪 Development checks

```powershell
cargo check
cargo build
cargo build --release
```

## Credits

- Built with Rust and [`windows-sys`](https://crates.io/crates/windows-sys).
- Uses the Microsoft RichEdit control (`Msftedit.dll`).
- UI inspired by Microsoft's classic WordPad sample (MIT License).
