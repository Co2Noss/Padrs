<p align="center">
  <img src="assets/padrs-logo.png" alt="Padrs logo" width="160">
</p>

<h1 align="center">Padrs</h1>

<p align="center"><em>Pronounced <strong>Padders</strong> (<code>/ˈpæd.ərz/</code>)</em></p>

<p align="center"><strong>Crisp, crate-friendly, and directly ties a notepad to Rust.</strong></p>

<p align="center">
  <img alt="Rust 2021" src="https://img.shields.io/badge/Rust-2021-orange">
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-blue">
  <img alt="Win32 and RichEdit" src="https://img.shields.io/badge/UI-Win32%20%2B%20RichEdit%204.1-2b3642">
  <img alt="No telemetry" src="https://img.shields.io/badge/telemetry-none-success">
  <a href="https://github.com/Co2Noss/Padrs/actions/workflows/windows-build.yml"><img alt="Windows CI" src="https://github.com/Co2Noss/Padrs/actions/workflows/windows-build.yml/badge.svg"></a>
  <a href="https://github.com/Co2Noss/Padrs/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Co2Noss/Padrs"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-blue"></a>
  <a href="https://co2noss.github.io/Padrs/"><img alt="Website" src="https://img.shields.io/badge/website-Padrs-ff7a2f"></a>
</p>

Padrs is a small, native rich text editor for Windows. It uses the Windows RichEdit control and a classic WordPad-style ribbon, packaged as one portable executable with no installer, ads, or telemetry.

![Padrs showing its Home ribbon, ruler, and a document with an embedded picture](docs/screenshots/padrs.png)

## Why the name Padrs?

Padrs joins **pad** (notepad) with **Rust** and the language's crate culture. It is a pad for Windows, written in Rust, with no web view or extra runtime to carry around.

## 📥 Download

Ready-to-run builds are attached to [GitHub Releases](https://github.com/Co2Noss/Padrs/releases). Download `padrs.exe` from the latest release and run it; no installer is needed. Visit the [Padrs website](https://co2noss.github.io/Padrs/) for a visual tour, shortcuts, and download links.

The [Windows build workflow](.github/workflows/windows-build.yml) builds, tests, and attaches `padrs.exe` on every push and pull request. On each push to `main`, it reads the version from `Cargo.toml` and publishes a GitHub release titled `Padrs v<version>` (for example `Padrs v0.1.0` with tag `v0.1.0`) when that tag does not already exist.

### VirusTotal scan

On every push to `main`, the release job also uploads the newly built `padrs.exe` to [VirusTotal](https://www.virustotal.com/) through the VirusTotal API v3 and waits for the analysis to finish. The scan result and the report link (`https://www.virustotal.com/gui/file/<sha256>`) are written to the workflow run's Summary. The same link is appended to the GitHub release notes the first time a release is scanned.

The scan uses the `VT_API_KEY` repository secret, which must contain a VirusTotal API key. The key is passed through an environment variable and is never printed. If the secret is missing or empty, the step prints a warning and skips the scan without failing the build. A clean VirusTotal result is not a guarantee that the file is safe; you can review the source and build the executable yourself.

## ✨ Features

### Classic WordPad-style ribbon

- Blue tab strip with **File**, **Home**, and **View**, plus a **Help** button in the top-right corner that opens the About box.
- The tabs and Help button are real owner-draw buttons, so they work with the keyboard, Tab focus, screen readers, and UI Automation.
- **Home** groups:
  - All ribbon action buttons have icons, and active toggles show a blue outline with a light blue fill.
  - **Clipboard:** Paste, Cut, Copy.
  - **Font:** font family, size, bold, italic, underline, strikethrough, three quick text colors (charcoal, ribbon blue, and Padrs orange), and the Font dialog.
  - **Paragraph:** bullets and left, center, or right alignment.
  - **Insert:** Picture and Date and time.
  - **Editing:** Find, Replace, and Select all.
- **View** tab: Show ruler toggle, Word Wrap toggle, 100%, 125%, and 150% zoom presets, a 50–200% zoom slider with minus and plus buttons, and Print Preview.
- **File** menu: New, Open, Save, Save As, Print, Print Preview, Page Margins, Recent Files, About Padrs, and Exit.

### Rich text editing

- Opens and saves Rich Text Format (`.rtf`) and plain text (`.txt`).
- Keeps formatting when saving and opening RTF files.
- Character formatting: font, size, bold, italic, underline, strikethrough, and color.
- Paragraph formatting: bullets and left, center, or right alignment.
- Undo and redo, cut, copy, paste, clear, and select all.
- Find and Replace with match case, Replace and Replace All, and Find Next.
- Insert date and time.
- **Insert Picture:** choose a PNG, JPEG, or BMP image (up to 16 MB). The image is embedded in the document as standard RTF `\pict` data, so it is kept when you save and reopen an RTF file.

### Ruler, margins, and printing

- Interactive ruler below the ribbon with orange left indent, first-line indent, and right indent markers. Drag a marker to change the indent of the current paragraph, or hide the ruler from the View tab.
- Page margin presets in **File > Page Margins**: 0.5 inch, 0.75 inch, 1 inch, and 1.25 inch. The selected preset is used for printing and print preview and is reflected in the ruler.
- **Print Preview** opens a modeless preview window with Print..., Previous, Next, and Close, and a `Page X of Y` counter. Pages are laid out with `EM_FORMATRANGE` using the selected page margin and the default printer paper size (Letter if no printer is available).
- Print through the Windows print dialog.

### Recent files

- **File > Recent Files** lists the last 8 opened or saved documents, newest first.
- The list is stored in `%LOCALAPPDATA%\Padrs\recent.txt`.
- **Clear recent files** empties the list. Missing files are removed when you try to open them.

### Desktop behavior

- Remembers the last window position, size, and maximized state in `%LOCALAPPDATA%\Padrs\window.txt`. If no new setting exists, Padrs reads the old `%LOCALAPPDATA%\WordPadRust\window.txt` and migrates it.
- The status bar shows the caret line and column, word count, zoom percentage, and document state (Ready, Modified, or Saved).
- Checks the saved position against connected monitors. If the old screen is gone, the window opens on a visible screen instead.
- Uses a dark title bar when Windows is in dark app mode.
- PerMonitorV2 DPI aware. When the window moves to a monitor with a different DPI, controls are re-laid out for the new scale.
- Opens a file passed on the command line.
- Accepts files dropped onto the window.
- Runs as a standard user. No Administrator rights are needed.

### Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New document |
| `Ctrl+O` | Open |
| `Ctrl+S` | Save |
| `Ctrl+Shift+S` | Save As |
| `Ctrl+P` | Print |
| `Ctrl+Shift+P` | Print Preview |
| `Ctrl+Shift+I` | Insert Picture |
| `F1` | About Padrs |
| `Alt+F` / `Alt+H` / `Alt+V` | Open the File menu / switch to Home / switch to View |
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
- Windows SDK `rc.exe` at build time. `build.rs` uses it to compile the icon and version resources; it searches `RC`, `WindowsSdkVerBinPath`, `WindowsSdkDir`, and the default Windows Kits folders.
- `Msftedit.dll`, the Windows RichEdit control, is part of Windows and needs no extra install.

The release profile uses `opt-level = "s"`, LTO, symbol stripping, and `panic = "abort"`. The result is one small `padrs.exe` that you can copy anywhere.

## 📝 File formats and limits

| Format | Extension | Notes |
| --- | --- | --- |
| Rich Text Format | `.rtf` | Default for rich text. Keeps character and paragraph formatting and embedded pictures. |
| Plain text | `.txt` | Text only. |

- Padrs uses RTF for rich text. It does not read or write `.docx` files.
- A file without a known extension is opened as RTF when it starts with `{\rtf`; otherwise it is read as plain text.
- Plain text files with a UTF-8, UTF-16 LE, or UTF-16 BE byte order mark are decoded with that encoding. BOM-less valid UTF-8 is kept as UTF-8. BOM-less non-UTF-8 data falls back to the system ANSI code page, matching normal Windows text files.
- Insert Picture accepts PNG, JPEG, and BMP images up to 16 MB. Embedded pictures are saved in RTF; saving as `.txt` keeps only the text.

## 🗂️ Project structure

```text
.github/workflows/windows-build.yml  CI: fmt, clippy, tests, release build, artifact, GitHub release, VirusTotal scan
.github/workflows/pages.yml  Deploys the site/ folder to GitHub Pages
site/                      Static Padrs landing website
scripts/virustotal.ps1     Uploads padrs.exe to VirusTotal and writes the report link
Cargo.toml, Cargo.lock     Package metadata and locked dependencies
build.rs                   Compiles the icon with rc.exe and embeds the manifest and version info
app.manifest               Common Controls v6 and PerMonitorV2 DPI awareness
LICENSE                    GNU General Public License v3.0 (GPL-3.0-only)
assets/padrs-logo.png      Padrs mark
assets/padrs.ico           Multi-size Windows icon (16 to 256 px)
docs/screenshots/padrs.png README screenshot
src/main.rs                Entry point, Win32 UI, ribbon, dialogs, file, ruler sync, and print logic
src/app_core.rs            Pure helper logic (window settings, formats, text decoding, recent files, word count) with 18 unit tests
src/ruler.rs               Interactive ruler control with indent markers
src/preview.rs             Modeless Print Preview window
src/image.rs               Insert Picture dialog, image validation, and RTF \pict streaming with 8 unit tests
src/richedit.rs            RichEdit 4.1 constants and structures
```

## 🔐 Privacy and security

- No network code, no telemetry, no ads, and no background service.
- Padrs reads and writes only the document files you choose and its own settings in `%LOCALAPPDATA%\Padrs\` (`window.txt` and `recent.txt`).
- The manifest requests `asInvoker`, so Padrs runs with standard user rights.

## ⚠️ Limitations

- Windows only.
- Rich text means RTF, not DOCX.
- Embedded pictures are limited to PNG, JPEG, and BMP up to 16 MB. Embedded objects and other advanced WordPad features are not included.
- Page margins are chosen from four presets; custom margins and custom paper sizes are not available.
- The UI is a focused subset of classic WordPad, not a complete clone.

## 🧪 Development checks

```powershell
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
```

These are the same checks the GitHub Actions Windows workflow runs. It also uploads `target/release/padrs.exe` as the `padrs-windows-x64` artifact and submits the release build to VirusTotal on pushes to `main`.

## License

Padrs is licensed under the GNU General Public License v3.0 only (`GPL-3.0-only`). See [LICENSE](LICENSE) for the full text.

## Credits

- Built with Rust and [`windows-sys`](https://crates.io/crates/windows-sys).
- Uses the Microsoft RichEdit control (`Msftedit.dll`).
- UI inspired by Microsoft's classic WordPad sample (MIT License).
