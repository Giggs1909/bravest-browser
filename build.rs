// Links the Bravest icon and version block into every exe this crate builds,
// so the taskbar, Explorer and Add/Remove Programs show the real mark.
// The resource script is generated here so the version block follows
// CARGO_PKG_VERSION instead of a hand-maintained constant that drifts.
// windres ships with the mingw toolchain; when it cannot be found the build
// still succeeds, just without the resources.
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn compile_resource(windres: &Path, rc: &Path, obj: &Path, target: Option<&str>) -> bool {
    let mut cmd = Command::new(windres);
    if let Some(t) = target {
        cmd.arg(format!("--target={t}"));
    }
    cmd.args(["-I", "assets"])
        .arg(rc)
        .args(["-O", "coff", "-o"])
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

// Cargo does not extend PATH with the mingw bin directory when the toolchain is
// selected by name, so a bare "windres" is often not resolvable even though the
// linker sitting next to it is. Probe the directory of every compiler/linker
// cargo was told about first, then the plain and cross-prefixed spellings.
fn windres_candidates(arch: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();

    if let Ok(w) = env::var("WINDRES") {
        if !w.is_empty() {
            out.push(PathBuf::from(w));
        }
    }
    for key in ["CC", "CXX", "AR", "LD"] {
        if let Ok(p) = env::var(key) {
            if let Some(dir) = Path::new(&p).parent() {
                out.push(dir.join("windres.exe"));
            }
        }
    }
    for (k, v) in env::vars() {
        if k.ends_with("_LINKER") {
            if let Some(dir) = Path::new(&v).parent() {
                out.push(dir.join("windres.exe"));
            }
        }
    }

    out.push(PathBuf::from("windres"));
    let prefix = match arch {
        "x86_64" => Some("x86_64-w64-mingw32"),
        "x86" => Some("i686-w64-mingw32"),
        "aarch64" => Some("aarch64-w64-mingw32"),
        _ => None,
    };
    if let Some(p) = prefix {
        out.push(PathBuf::from(format!("{p}-windres")));
    }
    out
}

fn resource_script(version: &str) -> String {
    let mut parts = version.split('.').map(|p| {
        p.split('-')
            .next()
            .and_then(|n| n.parse::<u16>().ok())
            .unwrap_or(0)
    });
    let a = parts.next().unwrap_or(0);
    let b = parts.next().unwrap_or(0);
    let c = parts.next().unwrap_or(0);
    format!(
        "1 ICON \"bravest.ico\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {a},{b},{c},0\n\
         PRODUCTVERSION {a},{b},{c},0\n\
         FILEFLAGSMASK 0x3fL\n\
         FILEFLAGS 0x0L\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         FILESUBTYPE 0x0L\n\
         BEGIN\n\
         \x20   BLOCK \"StringFileInfo\"\n\
         \x20   BEGIN\n\
         \x20       BLOCK \"040904b0\"\n\
         \x20       BEGIN\n\
         \x20           VALUE \"CompanyName\", \"Bravest\\0\"\n\
         \x20           VALUE \"FileDescription\", \"Bravest\\0\"\n\
         \x20           VALUE \"FileVersion\", \"{version}\\0\"\n\
         \x20           VALUE \"InternalName\", \"bravest\\0\"\n\
         \x20           VALUE \"OriginalFilename\", \"bravest.exe\\0\"\n\
         \x20           VALUE \"ProductName\", \"Bravest\\0\"\n\
         \x20           VALUE \"ProductVersion\", \"{version}\\0\"\n\
         \x20       END\n\
         \x20   END\n\
         \x20   BLOCK \"VarFileInfo\"\n\
         \x20   BEGIN\n\
         \x20       VALUE \"Translation\", 0x409, 1200\n\
         \x20   END\n\
         END\n"
    )
}

fn main() {
    println!("cargo:rerun-if-changed=assets/bravest.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");
    println!("cargo:rerun-if-env-changed=CC");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");

    // .rc resources are a PE concept and windres only exists on Windows; every
    // other target builds without the icon and version block.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let Ok(out_dir) = env::var("OUT_DIR") else {
        return;
    };
    let out_dir = PathBuf::from(out_dir);
    let rc = out_dir.join("bravest.rc");
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    if std::fs::write(&rc, resource_script(&version)).is_err() {
        println!("cargo:warning=cannot write the resource script; building without icon resources");
        return;
    }

    let obj = out_dir.join("icon.o");
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let (target, expected) = match arch.as_str() {
        "x86" => (Some("pe-i386"), 0x014c),
        "x86_64" => (Some("pe-x86-64"), 0x8664),
        "aarch64" => (Some("pe-aarch64"), 0xaa64),
        _ => (None, 0),
    };

    let mut built = false;
    for windres in windres_candidates(&arch) {
        let direct = target.is_some_and(|t| {
            compile_resource(&windres, &rc, &obj, Some(t)) && machine_of(&obj) == Some(expected)
        });
        if direct
            || (compile_resource(&windres, &rc, &obj, None) && machine_of(&obj) == Some(expected))
        {
            built = true;
            break;
        }
    }

    if built {
        println!("cargo:rustc-link-arg-bins={}", obj.display());
    } else {
        println!(
            "cargo:warning=windres cannot produce a {arch} resource; building without icon resources"
        );
    }
}
