use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(rc) = env::var("RC") {
        candidates.push(PathBuf::from(rc));
    }
    if let Ok(bin) = env::var("WindowsSdkVerBinPath") {
        candidates.push(PathBuf::from(bin).join("rc.exe"));
    }
    if let Ok(sdk) = env::var("WindowsSdkDir") {
        let bin = PathBuf::from(sdk).join("bin");
        push_versioned_rc(&bin, &mut candidates);
    }
    for root in [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ] {
        push_versioned_rc(Path::new(root), &mut candidates);
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn version_quad(version: &str) -> [u16; 4] {
    let mut parts = [0u16; 4];
    for (slot, part) in parts.iter_mut().zip(version.split('.')) {
        let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
        *slot = digits.parse().unwrap_or(0);
    }
    parts
}

fn push_versioned_rc(bin: &Path, candidates: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(bin) else {
        return;
    };
    let mut versions: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    versions.sort();
    versions.reverse();
    for version in versions {
        candidates.push(version.join("x64").join("rc.exe"));
        candidates.push(version.join("x86").join("rc.exe"));
    }
}

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set");
    let manifest = Path::new(&manifest_dir).join("app.manifest");

    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
    println!("cargo:rustc-link-arg=/MANIFESTUAC:level='asInvoker' uiAccess='false'");

    let icon = Path::new(&manifest_dir).join("assets").join("padrs.ico");
    println!("cargo:rerun-if-changed=assets/padrs.ico");
    if !icon.is_file() {
        panic!("missing icon file: {}", icon.display());
    }

    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".to_string());
    let [v0, v1, v2, v3] = version_quad(&version);
    let version_dotted = format!("{v0}.{v1}.{v2}.{v3}");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is set"));
    let rc_file = out_dir.join("padrs.rc");
    let res_file = out_dir.join("padrs.res");
    let icon_rc_path = icon.to_string_lossy().replace('\\', "/");
    let rc_content = format!(
        "1 ICON \"{}\"\n\n\
1 VERSIONINFO\n\
FILEVERSION {v0},{v1},{v2},{v3}\n\
PRODUCTVERSION {v0},{v1},{v2},{v3}\n\
FILEFLAGSMASK 0x3fL\n\
FILEFLAGS 0x0L\n\
FILEOS 0x40004L\n\
FILETYPE 0x1L\n\
FILESUBTYPE 0x0L\n\
BEGIN\n\
    BLOCK \"StringFileInfo\"\n\
    BEGIN\n\
        BLOCK \"040904b0\"\n\
        BEGIN\n\
            VALUE \"CompanyName\", \"Co2Noss\"\n\
            VALUE \"FileDescription\", \"Padrs - a crisp, crate-friendly native Windows rich text editor\"\n\
            VALUE \"FileVersion\", \"{version_dotted}\"\n\
            VALUE \"InternalName\", \"padrs\"\n\
            VALUE \"LegalCopyright\", \"Copyright (c) 2026 Charles Yost\"\n\
            VALUE \"OriginalFilename\", \"padrs.exe\"\n\
            VALUE \"ProductName\", \"Padrs\"\n\
            VALUE \"ProductVersion\", \"{version_dotted}\"\n\
        END\n\
    END\n\
    BLOCK \"VarFileInfo\"\n\
    BEGIN\n\
        VALUE \"Translation\", 0x409, 1200\n\
    END\n\
END\n",
        icon_rc_path
    );
    fs::write(&rc_file, rc_content).expect("write padrs.rc");

    let rc_exe = find_rc().expect("rc.exe from the Windows SDK was not found");
    let status = Command::new(&rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .status()
        .expect("run rc.exe");
    assert!(status.success(), "rc.exe failed with {status}");

    println!("cargo:rustc-link-arg={}", res_file.display());
}
