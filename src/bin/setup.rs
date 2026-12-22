//! Bravest installer — one self-contained exe that carries the release build,
//! drops it under %LOCALAPPDATA%\Bravest\Application, wires the Start Menu and
//! Desktop shortcuts, and registers itself in Add/Remove Programs. The window
//! follows the official Brave setup: light card, lion, install location row,
//! one orange Install button, real progress, then Launch + Done. Real Brave is
//! a separate install and is never touched.

// Release builds are a GUI app: without this the setup exe opens a console
// window behind the wizard.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
use std::env;
#[cfg(windows)]
use std::fs;
#[cfg(windows)]
use std::io::Write;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;
#[cfg(windows)]
use std::time::Duration;

#[cfg(windows)]
use base64::Engine as _;
#[cfg(windows)]
use tao::dpi::{LogicalPosition, LogicalSize};
#[cfg(windows)]
use tao::event::Event;
#[cfg(windows)]
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
#[cfg(windows)]
use tao::platform::windows::WindowExtWindows;
#[cfg(windows)]
use tao::window::WindowBuilder;
#[cfg(windows)]
use url::Url;
#[cfg(windows)]
use wry::dpi::{PhysicalPosition, PhysicalSize};
#[cfg(windows)]
use wry::{Rect, WebViewBuilder};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const VERSION: &str = "159.1.101.63";
#[cfg(windows)]
const SETUP_HTML: &str = include_str!("../setup.html");
#[cfg(windows)]
const LION_PNG: &[u8] = include_bytes!("../../assets/lion-orange-256.png");
#[cfg(windows)]
const PAYLOAD: &[u8] = include_bytes!("../../installer/payload/bravest.exe");
#[cfg(windows)]
const COPY_CHUNK: usize = 64 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg(windows)]
enum Phase {
    Idle,
    Picking,
    Installing,
    Finished,
    Failed,
}

#[cfg(windows)]
enum Msg {
    Step(u32, String),
    Done(Result<(), String>),
    Picked(Option<PathBuf>),
    Ipc(String),
}

#[cfg(windows)]
fn local_appdata() -> PathBuf {
    PathBuf::from(env::var("LOCALAPPDATA").unwrap_or_default())
}

#[cfg(windows)]
fn roaming_appdata() -> PathBuf {
    PathBuf::from(env::var("APPDATA").unwrap_or_default())
}

/// Real Brave keeps its own folder; Bravest gets a sibling so both products can
/// be installed side by side without either one overwriting the other.
#[cfg(windows)]
fn install_dir() -> PathBuf {
    target_for(&local_appdata())
}

/// The "Change" picker selects a base folder; the app always lands in
/// `<base>\Bravest\Application` so uninstall and shortcuts keep one shape.
#[cfg(windows)]
fn target_for(base: &Path) -> PathBuf {
    base.join("Bravest").join("Application")
}

#[cfg(windows)]
fn app_exe(dir: &Path) -> PathBuf {
    dir.join("bravest.exe")
}

#[cfg(windows)]
fn setup_copy(dir: &Path) -> PathBuf {
    dir.join("bravest-setup.exe")
}

#[cfg(windows)]
fn start_menu_lnk() -> PathBuf {
    roaming_appdata()
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Bravest.lnk")
}

#[cfg(windows)]
fn desktop_lnk() -> PathBuf {
    let profile = PathBuf::from(env::var("USERPROFILE").unwrap_or_default());
    let direct = profile.join("Desktop");
    if direct.is_dir() {
        direct.join("Bravest.lnk")
    } else {
        roaming_appdata().join("Desktop").join("Bravest.lnk")
    }
}

#[cfg(windows)]
fn uninstall_key() -> &'static str {
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Bravest"
}

#[cfg(windows)]
fn reg(args: &[String]) -> bool {
    Command::new("reg")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(windows)]
fn write_registry(dir: &Path) -> Result<(), String> {
    let key = uninstall_key();
    let icon = format!("\"{}\"", app_exe(dir).display());
    let uninstall = format!("\"{}\" --uninstall", setup_copy(dir).display());
    let location = dir.display().to_string();
    let size = (PAYLOAD.len() / 1024).to_string();

    let entries: Vec<[String; 3]> = vec![
        ["DisplayName".into(), "REG_SZ".into(), "Bravest".into()],
        ["DisplayVersion".into(), "REG_SZ".into(), VERSION.into()],
        ["Publisher".into(), "REG_SZ".into(), "Bravest".into()],
        ["DisplayIcon".into(), "REG_SZ".into(), icon],
        ["InstallLocation".into(), "REG_SZ".into(), location],
        ["UninstallString".into(), "REG_SZ".into(), uninstall],
        ["EstimatedSize".into(), "REG_DWORD".into(), size],
        ["NoModify".into(), "REG_DWORD".into(), "1".into()],
        ["NoRepair".into(), "REG_DWORD".into(), "1".into()],
    ];

    for [name, ty, data] in entries {
        let ok = reg(&[
            "add".into(),
            key.into(),
            "/v".into(),
            name,
            "/t".into(),
            ty,
            "/d".into(),
            data,
            "/f".into(),
        ]);
        if !ok {
            return Err(format!("could not write registry value (see {key})"));
        }
    }
    Ok(())
}

#[cfg(windows)]
fn create_shortcut(lnk: &Path, target: &Path, workdir: &Path) -> Result<(), String> {
    if let Some(parent) = lnk.parent() {
        let _ = fs::create_dir_all(parent);
    }
    // WScript.Shell is the one supported way to write a .lnk outside raw COM;
    // icon index 0 picks the embedded lion out of the exe.
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{lnk}');\
         $s.TargetPath='{target}';$s.WorkingDirectory='{wd}';$s.IconLocation='{target},0';\
         $s.Description='Bravest';$s.Save()",
        lnk = lnk.display(),
        target = target.display(),
        wd = workdir.display(),
    );
    Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("powershell refused to run: {e}"))?;
    if lnk.is_file() {
        Ok(())
    } else {
        Err(format!("shortcut not created: {}", lnk.display()))
    }
}

/// Writes the embedded browser in 64 KiB slices, reporting progress after each
/// one. The 6 ms beat keeps the bar visibly moving instead of snapping to the
/// end; the total cost is under a second for the 9 MB payload.
#[cfg(windows)]
fn write_payload(dest: &Path, proxy: &EventLoopProxy<Msg>) -> Result<(), String> {
    let mut file = fs::File::create(dest).map_err(|e| format!("cannot write app files: {e}"))?;
    let total_chunks = PAYLOAD.len().div_ceil(COPY_CHUNK).max(1);
    for (i, chunk) in PAYLOAD.chunks(COPY_CHUNK).enumerate() {
        file.write_all(chunk)
            .map_err(|e| format!("cannot write app files: {e}"))?;
        let pct = 10 + ((i + 1) * 56 / total_chunks) as u32;
        let _ = proxy.send_event(Msg::Step(pct, "Copying application files…".to_string()));
        std::thread::sleep(Duration::from_millis(6));
    }
    file.flush().map_err(|e| format!("cannot write app files: {e}"))?;
    Ok(())
}

#[cfg(windows)]
fn install(dir: &Path, proxy: &EventLoopProxy<Msg>) -> Result<(), String> {
    let step = |pct: u32, label: &str| {
        let _ = proxy.send_event(Msg::Step(pct, label.to_string()));
    };

    step(4, "Preparing…");
    fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;

    step(10, "Copying application files…");
    write_payload(&app_exe(dir), proxy)?;

    step(72, "Registering uninstaller…");
    let me = env::current_exe().map_err(|e| format!("cannot find setup image: {e}"))?;
    let copy = setup_copy(dir);
    if me != copy {
        fs::copy(&me, &copy).map_err(|e| format!("cannot place uninstaller: {e}"))?;
    }

    step(80, "Creating shortcuts…");
    create_shortcut(&start_menu_lnk(), &app_exe(dir), dir)?;
    create_shortcut(&desktop_lnk(), &app_exe(dir), dir)?;

    step(90, "Adding Bravest to Windows…");
    write_registry(dir)?;

    step(100, "Installation complete.");
    Ok(())
}

/// The installed copy of the uninstaller lives inside the folder it deletes;
/// a standalone `BravestSetup.exe --uninstall` falls back to the default path.
#[cfg(windows)]
fn uninstall_target() -> PathBuf {
    if let Ok(me) = env::current_exe() {
        let named_copy = me
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.eq_ignore_ascii_case("bravest-setup.exe"))
            .unwrap_or(false);
        if named_copy {
            if let Some(parent) = me.parent() {
                if parent.join("bravest.exe").is_file() {
                    return parent.to_path_buf();
                }
            }
        }
    }
    install_dir()
}

#[cfg(windows)]
fn uninstall() {
    let _ = fs::remove_file(start_menu_lnk());
    let _ = fs::remove_file(desktop_lnk());
    let _ = reg(&["delete".into(), uninstall_key().into(), "/f".into()]);

    // This image runs from inside the folder it must delete, so Windows holds
    // the file locked. Hand removal to a detached shell that waits us out; it
    // starts outside the folder because rmdir cannot delete its own cwd.
    // raw_arg, not arg: std would MSVC-quote the whole line and cmd would hand
    // rmdir a literal backslash-quote path, leaving the files behind.
    let cmdline = format!(
        "/c ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"",
        uninstall_target().display()
    );
    let _ = Command::new("cmd")
        .raw_arg(cmdline)
        .current_dir(env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

#[cfg(windows)]
fn launch_app(dir: &Path) {
    let exe = app_exe(dir);
    if exe.is_file() {
        let _ = Command::new(&exe).current_dir(dir).spawn();
    }
}

/// Native folder picker for the "Change" link. Runs on its own thread with a
/// single-threaded COM apartment and returns the chosen base folder.
#[cfg(windows)]
fn pick_folder(owner: isize, start: &Path) -> Option<PathBuf> {
    use windows::core::{w, HSTRING, IUnknown, PWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
        FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
        SIGDN_FILESYSPATH,
    };

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let initialized = hr.is_ok();
        let picked = (|| -> Option<PathBuf> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None::<&IUnknown>, CLSCTX_ALL).ok()?;
            let options = dialog.GetOptions().ok()?;
            dialog
                .SetOptions(
                    options
                        | FOS_PICKFOLDERS
                        | FOS_FORCEFILESYSTEM
                        | FOS_PATHMUSTEXIST
                        | FOS_NOCHANGEDIR,
                )
                .ok()?;
            let _ = dialog.SetTitle(w!("Select where Bravest is installed"));
            if start.is_dir() {
                let start_text = start.to_string_lossy();
                let start_h = HSTRING::from(start_text.as_ref());
                if let Ok(folder) =
                    SHCreateItemFromParsingName::<_, _, IShellItem>(&start_h, None::<&IBindCtx>)
                {
                    let _ = dialog.SetFolder(&folder);
                }
            }
            dialog
                .Show(Some(HWND(owner as *mut core::ffi::c_void)))
                .ok()?;
            let item = dialog.GetResult().ok()?;
            let name: PWSTR = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = name.to_string().ok().map(PathBuf::from);
            CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
            path
        })();
        if initialized {
            CoUninitialize();
        }
        picked
    }
}

/// wry hands `with_html` a `data:` URL and Chromium refuses top-level `data:`
/// navigation, so the wizard is materialised on disk and loaded over `file:`.
#[cfg(windows)]
fn page_url(html: &str) -> String {
    let dir = roaming_appdata().join("Bravest");
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("setup.html");
    let _ = fs::write(&path, html);
    Url::from_file_path(&path)
        .map(|u| u.to_string())
        .unwrap_or_else(|_| "about:blank".into())
}

#[cfg(windows)]
fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

#[cfg(windows)]
fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

// The installer is a Windows-only target; this stub keeps the bin linkable
// everywhere so a full-target build works on macOS and Linux.
#[cfg(not(windows))]
fn main() {}

// Build-time switch: `BRAVEST_SILENT=1` produces the "SilentSetup" asset, which
// installs with no window unless `/U` is passed. Same code path, distinct bytes.
#[cfg(windows)]
const SILENT_DEFAULT: bool = option_env!("BRAVEST_SILENT").is_some();

#[cfg(windows)]
fn main() {
    if env::args().any(|a| a == "--uninstall") {
        uninstall();
        return;
    }

    let silent = SILENT_DEFAULT || env::args().any(|a| a == "/S" || a == "--silent");
    if silent {
        let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
        let proxy = event_loop.create_proxy();
        let dir = install_dir();
        if let Err(e) = install(&dir, &proxy) {
            eprintln!("Bravest setup failed: {e}");
            std::process::exit(1);
        }
        launch_app(&dir);
        return;
    }

    let lion = base64::engine::general_purpose::STANDARD.encode(LION_PNG);
    let default_dir = install_dir();
    let html = SETUP_HTML
        .replace("__LION__", &lion)
        .replace(
            "__INSTALL_DIR__",
            &html_escape(&default_dir.to_string_lossy()),
        );
    let url = page_url(&html);

    let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let size = LogicalSize::new(500.0f64, 340.0f64);
    let mut builder = WindowBuilder::new()
        .with_title("Bravest Setup")
        .with_decorations(false)
        .with_resizable(false)
        .with_maximizable(false)
        .with_minimizable(false)
        .with_inner_size(size);

    if let Some(monitor) = event_loop.primary_monitor() {
        let sf = monitor.scale_factor();
        let ms = monitor.size();
        let x = ((ms.width as f64 / sf) - size.width) / 2.0;
        let y = ((ms.height as f64 / sf) - size.height) / 2.0;
        builder = builder.with_position(LogicalPosition::new(x.max(0.0), y.max(0.0)));
    }

    let window = builder.build(&event_loop).expect("setup window");

    let inner = window.inner_size();
    let bounds = Rect {
        position: PhysicalPosition::new(0, 0).into(),
        size: PhysicalSize::new(inner.width.max(1), inner.height.max(1)).into(),
    };

    let webview = WebViewBuilder::new()
        .with_url(url)
        .with_bounds(bounds)
        .with_document_title_changed_handler({
            let proxy = proxy.clone();
            move |title: String| {
                if let Some(body) = title.strip_prefix('S') {
                    if body.starts_with('{') {
                        let _ = proxy.send_event(Msg::Ipc(body.to_string()));
                    }
                }
            }
        })
        .build_as_child(&window)
        .expect("setup webview");

    let mut phase = Phase::Idle;
    let mut base = default_dir
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(local_appdata);
    let mut dir = default_dir;
    let owner = window.hwnd();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(Msg::Step(pct, label)) => {
                let _ = webview.evaluate_script(&format!(
                    "window.setStep({pct}, {});",
                    js_str(&label)
                ));
            }
            Event::UserEvent(Msg::Done(result)) => match result {
                Ok(()) => {
                    phase = Phase::Finished;
                    let _ = webview.evaluate_script("window.finish('Installation complete.');");
                }
                Err(err) => {
                    eprintln!("Bravest setup: {err}");
                    phase = Phase::Failed;
                    let _ = webview
                        .evaluate_script(&format!("window.fail({});", js_str(&err)));
                }
            },
            Event::UserEvent(Msg::Picked(picked)) => {
                if phase == Phase::Picking {
                    match picked {
                        Some(new_base) => {
                            base = new_base;
                            dir = target_for(&base);
                            phase = Phase::Idle;
                            let text = dir.to_string_lossy().to_string();
                            let _ = webview
                                .evaluate_script(&format!("window.setDir({});", js_str(&text)));
                        }
                        None => {
                            phase = Phase::Idle;
                            let _ = webview.evaluate_script("window.pickCancelled();");
                        }
                    }
                }
            }
            Event::UserEvent(Msg::Ipc(body)) => {
                let Ok(cmd) = serde_json::from_str::<serde_json::Value>(&body) else {
                    return;
                };
                match cmd.get("cmd").and_then(|c| c.as_str()).unwrap_or("") {
                    "drag" => {
                        let _ = window.drag_window();
                    }
                    "close" => {
                        *control_flow = ControlFlow::Exit;
                    }
                    "change" => {
                        if phase == Phase::Idle || phase == Phase::Failed {
                            phase = Phase::Picking;
                            let start = base.clone();
                            let px = proxy.clone();
                            std::thread::spawn(move || {
                                let picked = pick_folder(owner, &start);
                                let _ = px.send_event(Msg::Picked(picked));
                            });
                        }
                    }
                    "install" => {
                        if phase == Phase::Idle || phase == Phase::Failed {
                            phase = Phase::Installing;
                            let target = dir.clone();
                            let px = proxy.clone();
                            std::thread::spawn(move || {
                                let result = install(&target, &px);
                                let _ = px.send_event(Msg::Done(result));
                            });
                        }
                    }
                    "done" => {
                        if phase == Phase::Finished {
                            let launch = cmd
                                .get("launch")
                                .and_then(|b| b.as_bool())
                                .unwrap_or(false);
                            if launch {
                                launch_app(&dir);
                            }
                            *control_flow = ControlFlow::Exit;
                        }
                    }
                    _ => {}
                }
            }
            Event::WindowEvent {
                event: tao::event::WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
