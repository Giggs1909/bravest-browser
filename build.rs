// Links the Bravest icon and version block into every exe this crate builds,
// so the taskbar, Explorer and Add/Remove Programs show the real mark.
// windres ships with the mingw toolchain on PATH; if it is missing the build
// still succeeds, just without the resources.
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn compile_resource(windres: &str, obj: &Path, target: Option<&str>) -> bool {
    let mut cmd = Command::new(windres);
    if let Some(t) = target {
        cmd.arg(format!("--target={t}"));
    }
    cmd.args(["-I", "assets", "assets/icon.rc", "-O", "coff", "-o"])
        .arg(obj)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

// MinGW's windres emits an object for the host arch when it only knows one
// target, so linking an x64 icon.o into an ARM64 exe fails with LNK1112.
// Reading the COFF machine field is the cheap way to refuse that object.
fn machine_of(obj: &Path) -> Option<u16> {
    let bytes = std::fs::read(obj).ok()?;
    if bytes.len() < 2 {
        return None;
    }
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.rc");
    println!("cargo:rerun-if-changed=assets/bravest.ico");

    // .rc resources are a PE concept and windres only exists on Windows; every
    // other target builds without the icon and version block.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let Ok(out_dir) = env::var("OUT_DIR") else {
        return;
    };
    let obj = PathBuf::from(out_dir).join("icon.o");
    let windres = env::var("WINDRES").unwrap_or_else(|_| "windres".to_string());
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let (target, expected) = match arch.as_str() {
        "x86" => (Some("pe-i386"), 0x014c),
        "x86_64" => (Some("pe-x86-64"), 0x8664),
        "aarch64" => (Some("pe-aarch64"), 0xaa64),
        _ => (None, 0),
    };

    let mut built = target.is_some_and(|t| {
        compile_resource(&windres, &obj, Some(t)) && machine_of(&obj) == Some(expected)
    });
    if !built {
        built = compile_resource(&windres, &obj, None) && machine_of(&obj) == Some(expected);
    }

    if built {
        println!("cargo:rustc-link-arg-bins={}", obj.display());
    } else {
        println!(
            "cargo:warning=windres cannot produce a {arch} resource; building without icon resources"
        );
    }
}
