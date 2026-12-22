// Links the Brave lion icon and version block into every exe this crate builds,
// so the taskbar, Explorer and Add/Remove Programs show the real mark.
// windres ships with the mingw toolchain on PATH; if it is missing the build
// still succeeds, just without the resources.
use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.rc");
    println!("cargo:rerun-if-changed=assets/bravest.ico");

    // .rc resources are a PE concept and windres only exists on Windows; every
    // other target builds without the icon and version block.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let Ok(out_dir) = env::var("OUT_DIR") else { return };
    let obj = PathBuf::from(out_dir).join("icon.o");
    let windres = env::var("WINDRES").unwrap_or_else(|_| "windres".to_string());

    let built = Command::new(&windres)
        .args(["-I", "assets", "assets/icon.rc", "-O", "coff", "-o"])
        .arg(&obj)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if built {
        println!("cargo:rustc-link-arg-bins={}", obj.display());
    } else {
        println!("cargo:warning=windres not found; building without icon resources");
    }
}
