//! Bravest — a Brave-style browser shell in Rust: tao window, wry child
//! webviews (one chrome strip + one webview per tab), Shields engine.

// Release builds are a GUI app: without this the exe opens a console window
// behind the browser. Debug keeps the console so logs stay visible.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Settings, theme tokens and Shields live in the shared crate so the desktop,
// Android and iOS shells run one implementation, not three.
use bravest_core::{bangs, config, net, shields};
// Win32 GDI PrintWindow capture; the crate has no cross-platform capture path.
#[cfg(windows)]
mod shot;

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

#[cfg(windows)]
use base64::Engine as _;
#[cfg(windows)]
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};
use tao::dpi::PhysicalSize as WinPhysical;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Fullscreen, Icon, Window, WindowBuilder};
use url::Url;
#[cfg(windows)]
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE, COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES,
    COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE, COREWEBVIEW2_PRINT_DIALOG_KIND_SYSTEM,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST, ICoreWebView2_16, ICoreWebView2Environment,
    ICoreWebView2Profile2,
};
#[cfg(windows)]
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, ClearBrowsingDataCompletedHandler,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    WebResourceRequestedEventHandler, take_pwstr,
};
#[cfg(windows)]
use windows::Win32::System::Com::IStream;
#[cfg(windows)]
use windows::Win32::UI::Shell::SHCreateMemStream;
#[cfg(windows)]
use windows::core::{HSTRING, Interface, PWSTR};
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;
#[cfg(windows)]
use wry::WebViewExtWindows;
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{NewWindowResponse, Rect, WebView, WebViewBuilder};

use shields::Shields;

// 40px tab strip + 41px toolbar (1px of that is the bottom rule), measured off
// the real Brave window at 150% scaling: 121 physical px / 1.5.
const CHROME_H: f64 = 81.0;
// Bookmarks bar strip below the toolbar; only takes space when bookmarks exist.
const BOOKMARK_H: f64 = 34.0;
const SEARCH: &str = "https://search.brave.com/search?q=";
const CHROME_HTML: &str = include_str!("chrome.html");

// WebView2 opens a renderer per tab by default; a shell does not need that.
// wry REPLACES the option string when this is set, so the default feature
// list it installs has to be repeated here or the built-in pages break.
const BROWSER_FLAGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,\
msEdgeCollections,msEdgeSidebarV2,msEdgeShoppingAssistant,msEdgeWebCapture,msEdgeWorkspaces,\
msEdgeCopilot,msEdgeAutofill,msEdgeTranslate,msEdgeReadAloud,msEdgeDrop,msEdgeWallet,\
msEdgeImmersiveReader \
--process-per-site --renderer-process-limit=4 \
--disable-background-networking --disable-component-update --disable-domain-reliability \
--disable-sync --disable-breakpad --no-first-run --no-default-browser-check \
--disk-cache-size=134217728";

// why: WebView2's stock UA advertises `Edg/`, so the brand is replaced the same
// way Brave replaces Chromium's, keeping the Chromium token for site compatibility.
fn browser_args() -> String {
    let mut args = String::from(BROWSER_FLAGS);
    // The UA is full of spaces, so the value is quoted; Chromium's command-line
    // parser strips the quotes before the switch reaches the network stack.
    #[cfg(windows)]
    {
        args.push_str(" --user-agent=\"");
        args.push_str(&user_agent());
        args.push('"');
    }
    args
}

#[cfg(windows)]
fn user_agent() -> String {
    format!(
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) \
Chrome/{}.0.0.0 Safari/537.36 Bravest/{}",
        webview2_major(),
        env!("CARGO_PKG_VERSION"),
    )
}

// WebKitGTK and WKWebView ship a UA with no brand token, so the brand is
// appended the same way Brave appends its own over Chromium's.
#[cfg(not(windows))]
fn user_agent() -> String {
    let platform = if cfg!(target_os = "macos") {
        "Macintosh; Intel Mac OS X 10_15_7"
    } else {
        "X11; Linux x86_64"
    };
    format!(
        "Mozilla/5.0 ({platform}) AppleWebKit/537.36 (KHTML, like Gecko) \
Chrome/159.0.0.0 Safari/537.36 Bravest/{}",
        env!("CARGO_PKG_VERSION"),
    )
}

// Only WebView2 takes a raw command-line switch; the WebKit builds take the UA
// through the builder. A trait keeps both call sites a single token.
trait Branded<'a> {
    fn branded(self) -> WebViewBuilder<'a>;
}

#[cfg(windows)]
impl<'a> Branded<'a> for WebViewBuilder<'a> {
    fn branded(self) -> WebViewBuilder<'a> {
        self.with_additional_browser_args(browser_args())
    }
}

#[cfg(not(windows))]
impl<'a> Branded<'a> for WebViewBuilder<'a> {
    fn branded(self) -> WebViewBuilder<'a> {
        self.with_user_agent(user_agent())
    }
}

// Evergreen WebView2 records its version in the EdgeUpdate client key: the
// WOW6432Node copy is the one 64-bit installs carry, the plain key the 32-bit
// ones. 159 is this machine's runtime major, used only when both reads miss.
#[cfg(windows)]
fn webview2_major() -> u32 {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};

    const KEYS: [&str; 2] = [
        r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    ];

    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    for key in KEYS {
        let subkey = wide(key);
        let value = wide("pv");
        let mut buf = [0u16; 64];
        let mut size = (buf.len() * 2) as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                windows::core::PCWSTR(subkey.as_ptr()),
                windows::core::PCWSTR(value.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS {
            continue;
        }
        // size is bytes and includes the terminator.
        let len = (size as usize / 2).min(buf.len());
        let text = String::from_utf16_lossy(&buf[..len]);
        if let Some(major) = text
            .split('.')
            .next()
            .and_then(|s| s.trim_end_matches('\0').parse().ok())
        {
            return major;
        }
    }
    159
}

const START_HTML: &str = include_str!("start.html");
const HISTORY_HTML: &str = include_str!("history.html");
const BOOKMARKS_HTML: &str = include_str!("bookmarks.html");
const SETTINGS_HTML: &str = include_str!("settings.html");
const DOWNLOADS_HTML: &str = include_str!("downloads.html");
const WELCOME_HTML: &str = r#"<!doctype html><html><head><meta charset="utf-8">
<title>Welcome to Bravest</title>
<script>(function(){function a(t){var s=document.documentElement.style;for(var k in t){if(!Object.prototype.hasOwnProperty.call(t,k))continue;if(k==='scheme'){s.colorScheme=t[k];}else{s.setProperty('--'+k,t[k]);}}}window.__bravestApplyTheme=a;try{a(__THEME_TOKENS__);}catch(e){}})();</script>
<style>
  :root{color-scheme:dark}
  *{box-sizing:border-box}
  body{margin:0;height:100vh;display:flex;align-items:center;justify-content:center;
       background:var(--bg,#000);color:var(--fg,#f1f3f4);font:14px/1.55 "Segoe UI",system-ui,sans-serif;
       user-select:none}
  .card{width:min(640px,88vw);text-align:center}
  .logo{width:96px;height:96px;display:block;margin:0 auto 16px}
  h1{font-size:27px;font-weight:600;margin:0 0 8px;letter-spacing:.2px}
  .sub{color:var(--dim,#a8a8a8);margin:0 0 28px}
  .feats{display:flex;gap:12px;margin-bottom:26px;text-align:left}
  .feat{flex:1;background:var(--panel,#0a0a0a);border:1px solid var(--line,#262626);border-radius:12px;padding:13px 15px}
  .feat b{display:block;font-size:13px;margin-bottom:3px}
  .feat span{color:var(--dim,#a8a8a8);font-size:12px}
  .imp{display:flex;align-items:center;justify-content:center;gap:9px;
       color:var(--dim,#a8a8a8);font-size:13px;margin-bottom:22px}
  .imp input{width:15px;height:15px;accent-color:var(--accent,#fff)}
  button{font:inherit;font-size:14px;font-weight:600;border:0;border-radius:999px;
         background:var(--accent,#fff);color:var(--bg,#000);padding:12px 34px;cursor:pointer}
  button:hover{filter:brightness(.85)}
</style></head><body><div class="card">
  <img class="logo" src="data:image/png;base64,__LION__" alt="Bravest">
  <h1>Welcome to Bravest</h1>
  <p class="sub">Browse faster, safer, and with a browser that puts you first.</p>
  <div class="feats">
    <div class="feat"><b>Tracker blocking</b><span>Ads and trackers blocked out of the box.</span></div>
    <div class="feat"><b>Private search</b><span>Bravest Search, no profiling, no tracking.</span></div>
    <div class="feat"><b>Faster pages</b><span>Less to load means less waiting.</span></div>
  </div>
  <label class="imp"><input type="checkbox" checked>Import bookmarks and settings</label>
  <button id="go">Start browsing</button>
</div>
<script>
  document.getElementById('go').addEventListener('click', function () {
    (window.__bravestPost || function (m) { document.title = 'B' + JSON.stringify(m); })({ cmd: 'welcome_done' });
  });
</script></body></html>"#;

const LION: &str = include_str!("../assets/bravest.b64");

// No direct `windows` crate dependency here; the one user32 call needed to
// restack the chrome webview is declared against its raw HWND instead.
#[cfg(windows)]
unsafe extern "system" {
    fn SetWindowPos(
        hwnd: *mut core::ffi::c_void,
        insert_after: *mut core::ffi::c_void,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
}

/// wry's `with_html` hands WebView2 a `data:` URL, and Chromium refuses
/// top-level `data:` navigation — the page stays blank. Materialise built-in
/// pages under %APPDATA%\Bravest and load them over `file:` instead.
/// New-tab quick links: explicit custom tiles when set, otherwise one tile per
/// host from real history, newest first. Capped at 12 for the grid.
fn ntp_sites(cfg: &config::Config) -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    let mut sites: Vec<Value> = Vec::new();
    if !cfg.ntp_sites.is_empty() {
        for u in &cfg.ntp_sites {
            if sites.len() == 12 {
                break;
            }
            if (u.starts_with("http://") || u.starts_with("https://")) && seen.insert(u.clone()) {
                sites.push(json!({ "label": bookmark_label(u), "url": u }));
            }
        }
        return sites;
    }
    for u in cfg.history.iter().rev() {
        if let Some(h) = Shields::host_of(u) {
            if seen.insert(h.clone()) {
                sites.push(json!({ "label": h, "url": u }));
                if sites.len() == 6 {
                    break;
                }
            }
        }
    }
    sites
}

fn start_url(cfg: &config::Config) -> String {
    // The new-tab page carries the same brand mark as the toolbar. Quick-link
    // tiles are baked in at page build time: the page's own ntp_ready IPC
    // still refreshes them, but a tile row must not depend on that message
    // winning a race with page load.
    let seed = serde_json::to_string(&ntp_sites(cfg)).unwrap_or_else(|_| "[]".into());
    page_url(
        "start.html",
        &themed(
            &START_HTML
                .replace("__LION__", LION.trim())
                .replace("__SEED__", &seed),
            cfg,
        ),
    )
}

/// Private new-tab page: same shell as the new tab, but quick links are empty
/// because private tabs never read or write history. A separate file name
/// keeps `page_url`'s content-compare rewrite from thrashing between them.
fn private_url(cfg: &config::Config) -> String {
    page_url(
        "private.html",
        &themed(
            &START_HTML
                .replace("__LION__", LION.trim())
                .replace("__SEED__", "[]"),
            cfg,
        ),
    )
}

/// History internal page, seeded from real history at open time (newest first).
fn history_url(cfg: &config::Config) -> String {
    let sites: Vec<Value> = cfg
        .history
        .iter()
        .enumerate()
        .rev()
        .take(80)
        .map(|(i, u)| json!({ "i": i, "label": bookmark_label(u), "url": u }))
        .collect();
    let seed = serde_json::to_string(&sites).unwrap_or_else(|_| "[]".into());
    page_url(
        "history.html",
        &themed(
            &HISTORY_HTML
                .replace("__LION__", LION.trim())
                .replace("__SEED__", &seed),
            cfg,
        ),
    )
}

/// Bookmarks manager internal page, seeded from the starred list.
fn bookmarks_url(cfg: &config::Config) -> String {
    let sites: Vec<Value> = cfg
        .bookmarks
        .iter()
        .map(|u| json!({ "label": bookmark_label(u), "url": u }))
        .collect();
    let seed = serde_json::to_string(&sites).unwrap_or_else(|_| "[]".into());
    page_url(
        "bookmarks.html",
        &themed(
            &BOOKMARKS_HTML
                .replace("__LION__", LION.trim())
                .replace("__SEED__", &seed),
            cfg,
        ),
    )
}

/// Downloads page seed: `{i, name, url, path, ok, ts}` per entry, newest first,
/// capped at 100. `i` is the index in `cfg.downloads` so a row's button can be
/// matched back without relying on URL uniqueness.
fn downloads_seed(cfg: &config::Config) -> String {
    let rows: Vec<Value> = cfg
        .downloads
        .iter()
        .enumerate()
        .rev()
        .take(100)
        .map(|(i, d)| {
            json!({
                "i": i,
                "name": d.name,
                "url": d.url,
                "path": d.path,
                "ok": d.ok,
                "ts": d.ts,
            })
        })
        .collect();
    serde_json::to_string(&rows).unwrap_or_else(|_| "[]".into())
}

/// Downloads manager internal page, seeded from the persisted download history.
fn downloads_url(cfg: &config::Config) -> String {
    page_url(
        "downloads.html",
        &themed(
            &DOWNLOADS_HTML
                .replace("__LION__", LION.trim())
                .replace("__SEED__", &downloads_seed(cfg)),
            cfg,
        ),
    )
}

/// Settings internal page; the seed is the full customization state.
fn settings_url(cfg: &config::Config) -> String {
    let cur = if cfg.search_engine.is_empty() {
        "brave"
    } else {
        cfg.search_engine.as_str()
    };
    let seed = json!({
        "engine": cur,
        "homepage": cfg.homepage.clone().unwrap_or_default(),
        "showBookmarks": cfg.show_bookmarks,
        "restoreSession": cfg.restore_session,
        "ntpSites": cfg.ntp_sites,
        "closeLastTabExits": cfg.close_last_tab_exits,
        "defaultZoom": cfg.default_zoom,
        "searchUrl": cfg.search_url.clone().unwrap_or_default(),
        "httpsOnly": cfg.https_only,
        "theme": config::normalize_theme(&cfg.theme),
        "accent": config::normalize_hex(&cfg.accent).unwrap_or_else(|| "#ffffff".into()),
        "customBg": config::normalize_hex(&cfg.custom_bg).unwrap_or_else(|| "#000000".into()),
        "customPanel": config::normalize_hex(&cfg.custom_panel).unwrap_or_else(|| "#0d0d0d".into()),
        "customFg": config::normalize_hex(&cfg.custom_fg).unwrap_or_else(|| "#ffffff".into()),
    });
    let seed = serde_json::to_string(&seed).unwrap_or_else(|_| "{}".into());
    page_url(
        "settings.html",
        &themed(
            &SETTINGS_HTML
                .replace("__LION__", LION.trim())
                .replace("__SEED__", &seed),
            cfg,
        ),
    )
}

/// Normalise a user-typed homepage URL: empty clears it, a bare host gets
/// https://, anything that does not parse to http(s) is rejected.
fn clean_http_url(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    let full = if t.contains("://") {
        t.to_string()
    } else {
        format!("https://{t}")
    };
    match Url::parse(&full) {
        Ok(u) if matches!(u.scheme(), "http" | "https") && u.host_str().is_some() => {
            Some(u.to_string())
        }
        _ => None,
    }
}

/// True when `url` is one of the shell's own pages served from the data dir.
fn internal_page(url: &str) -> bool {
    let Ok(u) = Url::parse(url) else {
        return false;
    };
    if u.scheme() != "file" {
        return false;
    }
    let Ok(path) = u.to_file_path() else {
        return false;
    };
    let dir = config::data_dir();
    [
        "start.html",
        "history.html",
        "bookmarks.html",
        "settings.html",
        "downloads.html",
    ]
    .iter()
    .any(|n| path == dir.join(n))
}

fn page_url(name: &str, html: &str) -> String {
    let path = config::data_dir().join(name);
    if std::fs::read_to_string(&path).ok().as_deref() != Some(html) {
        let _ = std::fs::write(&path, html);
    }
    Url::from_file_path(&path)
        .map(|u| u.to_string())
        .unwrap_or_else(|_| "about:blank".into())
}

/// Fill the page's `__THEME_TOKENS__` placeholder with the resolved theme
/// variables. `theme_tokens` always returns an object, so the fallback only
/// fires if serde_json itself fails (never in practice).
fn themed(html: &str, cfg: &config::Config) -> String {
    let tokens = serde_json::to_string(&config::theme_tokens(cfg)).unwrap_or_else(|_| "{}".into());
    html.replace("__THEME_TOKENS__", &tokens)
}

/// `theme_tokens` `"bg"` token as the RGBA tuple wry/tao want. Anything that
/// is not `#rrggbb` falls back to opaque black, never panics.
fn theme_bg(cfg: &config::Config) -> (u8, u8, u8, u8) {
    let tokens = config::theme_tokens(cfg);
    let hex = tokens["bg"].as_str().unwrap_or("");
    let b = hex.as_bytes();
    if b.len() == 7 && b[0] == b'#' {
        let digit = |c: u8| match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        };
        let pair = |i: usize| Some(digit(b[i])? * 16 + digit(b[i + 1])?);
        if let (Some(r), Some(g), Some(bl)) = (pair(1), pair(3), pair(5)) {
            return (r, g, bl, 0xFF);
        }
    }
    (0x00, 0x00, 0x00, 0xFF)
}

enum Source {
    Url(String),
    Private(String),
}

enum AppEvent {
    ChromeIpc(String),
    PageIpc {
        tab: u64,
        msg: String,
    },
    Title {
        tab: u64,
        title: String,
    },
    Navigated {
        tab: u64,
        url: String,
    },
    NewWindow {
        url: String,
    },
    NetBlocked {
        tab: u64,
    },
    PageLoaded {
        tab: u64,
    },
    DownloadStarted {
        url: String,
        path: String,
    },
    DownloadDone {
        url: String,
        path: Option<String>,
        ok: bool,
    },
}

struct Tab {
    id: u64,
    view: WebView,
    url: String,
    /// Host of the current top-level document; the network shield matches
    /// subresource requests against this tab's per-site on/off state.
    doc_host: Arc<Mutex<String>>,
    title: String,
    /// Pinned tabs render as compact favicon-only chips and cluster left.
    pinned: bool,
    /// Private tabs keep their pages out of history, session restore, zoom
    /// persistence and the closed-tab stack.
    private: bool,
    /// Per-tab page zoom factor; Ctrl+= / Ctrl+- / Ctrl+0 drive it.
    zoom: f64,
    /// Last DOM class/id tokens reported by the page; generic cosmetic
    /// selectors are recomputed from these whenever shields flip back on.
    cosm_classes: Vec<String>,
    cosm_ids: Vec<String>,
}

struct App {
    window: Window,
    chrome: WebView,
    #[cfg(windows)]
    env: ICoreWebView2Environment,
    tabs: Vec<Tab>,
    active: u64,
    /// Second tab shown beside the active one, splitting the content area.
    /// Rendered to the right of the active tab; `None` when not split.
    split: Option<u64>,
    next_id: u64,
    shields: Arc<Mutex<Shields>>,
    stats: HashMap<String, u64>,
    cfg: config::Config,
    proxy: EventLoopProxy<AppEvent>,
    /// URLs of tabs closed this session, newest last — Ctrl+Shift+T pops one.
    closed: Vec<String>,
    /// The Brave menu is a DOM panel inside the chrome webview, so the chrome
    /// strip has to grow past its 81px while the panel hangs open over the page.
    menu_open: bool,
    /// F11: the chrome strip is hidden and the active page owns the window.
    fullscreen: bool,
    exit: bool,
    /// Last JSON pushed to the chrome strip. Title and navigation events fire
    /// many times per page load with identical state; re-evaluating the same
    /// string across the WebView2 boundary is pure waste.
    last_push: std::cell::RefCell<String>,
}

impl App {
    fn new(window: Window, proxy: EventLoopProxy<AppEvent>, cfg: config::Config) -> Self {
        let user_lists = config::user_lists();
        let mut sources: Vec<&str> = Shields::bundled_list_texts();
        sources.extend(user_lists.iter().map(String::as_str));
        let cache_path = config::data_dir().join("shields-cache.bin");
        let shields = Arc::new(Mutex::new(Shields::new_cached(
            cfg.shields.clone(),
            &sources,
            &cache_path,
        )));

        let extra = CHROME_H
            + if cfg.show_bookmarks && !cfg.bookmarks.is_empty() {
                BOOKMARK_H
            } else {
                0.0
            };
        let chrome = WebViewBuilder::new()
            // The menu panel hangs below the strip while it is open; the
            // webview has to be see-through there or it paints white over the page.
            .with_transparent(true)
            // Ignored while transparent, kept so the chrome paints the theme
            // colour if transparency ever drops off (e.g. non-Windows).
            .with_background_color(theme_bg(&cfg))
            .branded()
            .with_url(page_url(
                "chrome.html",
                &themed(&CHROME_HTML.replace("__LION__", LION.trim()), &cfg),
            ))
            .with_bounds(Self::chrome_rect(&window, false, extra))
            // wry's postMessage handler never fires in this build (proven by
            // instrumentation), so chrome.html routes every command through the
            // document title as "B" + JSON. This handler is the receiving end.
            .with_document_title_changed_handler({
                let proxy = proxy.clone();
                move |title: String| {
                    if let Some(body) = title.strip_prefix('B') {
                        if body.starts_with('{') {
                            let _ = proxy.send_event(AppEvent::ChromeIpc(body.to_string()));
                        }
                    }
                }
            });
        // WebView2's built-in browser accelerators (Ctrl+F, F11, F5, F12) eat
        // keys before the DOM sees them; chrome.html and PAGE_KEYS_JS own those
        // chords instead.
        #[cfg(windows)]
        let chrome = chrome.with_browser_accelerator_keys(false);
        let chrome = chrome.build_as_child(&window).expect("chrome webview");

        #[cfg(windows)]
        let env = chrome.environment();

        let mut app = Self {
            window,
            chrome,
            #[cfg(windows)]
            env,
            tabs: Vec::new(),
            active: 0,
            split: None,
            next_id: 1,
            shields,
            stats: HashMap::new(),
            cfg,
            proxy,
            closed: Vec::new(),
            menu_open: false,
            fullscreen: false,
            exit: false,
            last_push: Default::default(),
        };
        // First run shows Brave's welcome page once, exactly like the real
        // browser; the flag is persisted so a restart lands on the new tab.
        let restore = if app.cfg.restore_session {
            app.cfg.session.clone()
        } else {
            Vec::new()
        };
        if app.cfg.welcomed {
            if restore.is_empty() {
                app.open_tab(Source::Url(start_url(&app.cfg)));
            } else {
                let want = app.cfg.session_active as usize;
                for url in &restore {
                    app.open_tab(Source::Url(url.clone()));
                }
                // Brave brings the window back on the tab you were looking at,
                // not the last one it happened to open.
                if let Some(tab) = app.tabs.get(want.min(app.tabs.len() - 1)) {
                    let id = tab.id;
                    app.select_tab(id);
                }
                // Pinned tabs come back pinned. `remember` rewrites the list
                // from the live flags, so an entry whose tab is gone drops here.
                let pinned = app.cfg.pinned.clone();
                for url in &pinned {
                    if let Some(t) = app.tabs.iter_mut().find(|t| &t.url == url) {
                        t.pinned = true;
                    }
                }
            }
        } else {
            app.cfg.welcomed = true;
            config::save(&app.cfg);
            let welcome = themed(&WELCOME_HTML.replace("__LION__", LION.trim()), &app.cfg);
            app.open_tab(Source::Url(page_url("welcome.html", &welcome)));
        }
        app
    }

    /// Logical height of the chrome webview: toolbar + optional bookmarks bar.
    fn chrome_height(&self) -> f64 {
        CHROME_H
            + if self.cfg.show_bookmarks && !self.cfg.bookmarks.is_empty() {
                BOOKMARK_H
            } else {
                0.0
            }
    }

    // Bounds must be physical pixels: wry applies metric sizes to the WebView2
    // controller as-is, so a LogicalSize on a 150% display renders the webview
    // 1.5x the window and the right edge of the chrome falls off-screen.
    fn chrome_rect(window: &Window, menu_open: bool, height: f64) -> Rect {
        let s = window.inner_size();
        // While the menu is open the chrome webview covers the whole window:
        // it is transparent, so the page still shows through, and any click
        // that misses the panel lands on it and closes the menu the way a
        // real app menu does.
        let h = if menu_open {
            s.height.max(1)
        } else {
            ((height * window.scale_factor()) as u32).max(1)
        };
        Rect {
            position: PhysicalPosition::new(0, 0).into(),
            size: PhysicalSize::new(s.width.max(1), h).into(),
        }
    }

    /// Page webviews are created after the chrome webview, so they sit above it
    /// in Win32 z-order. While the app menu is open the chrome webview covers the
    /// whole window and has to be on top or the panel hides behind the page.
    #[cfg(windows)]
    fn stack_chrome(&self, top: bool) {
        // HWND_TOP = 0, HWND_BOTTOM = 1; SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE.
        // HWND_TOPMOST (-1) is a silent no-op on WS_CHILD windows: on a child,
        // hWndInsertAfter must be a sibling or HWND_TOP.
        let after = if top {
            0isize as *mut core::ffi::c_void
        } else {
            1isize as *mut core::ffi::c_void
        };
        unsafe {
            SetWindowPos(self.chrome.hwnd().0, after, 0, 0, 0, 0, 0x0013);
        }
    }

    /// Child webviews stack in creation order off Windows, and wry exposes no
    /// z-order call there: the chrome strip is built first, so it stays under
    /// the pages and the menu panel needs no restacking.
    #[cfg(not(windows))]
    fn stack_chrome(&self, _top: bool) {}

    fn content_rect(&self) -> Rect {
        let h = (self.chrome_height() * self.window.scale_factor()) as u32;
        let s = self.window.inner_size();
        Rect {
            position: PhysicalPosition::new(0, h).into(),
            size: PhysicalSize::new(s.width.max(1), s.height.saturating_sub(h).max(1)).into(),
        }
    }

    fn open_tab(&mut self, source: Source) {
        let id = self.next_id;
        self.next_id += 1;
        let (initial_url, private) = match source {
            Source::Url(url) => (url, false),
            Source::Private(url) => (url, true),
        };
        let doc_host = Arc::new(Mutex::new(
            Shields::host_of(&initial_url).unwrap_or_default(),
        ));
        let nav_host = Arc::clone(&doc_host);
        let init = self.shields.lock().unwrap().init_script();
        let init_zoom = Shields::host_of(&initial_url)
            .and_then(|h| self.cfg.zoom.get(&h).copied())
            .unwrap_or(self.cfg.default_zoom);
        let bounds = self.content_rect();
        let proxy = self.proxy.clone();
        let p_ipc = proxy.clone();
        let p_title = proxy.clone();
        let p_nav = proxy.clone();
        let p_new = proxy.clone();
        let p_ds = proxy.clone();
        let p_dd = proxy.clone();
        let guard = Arc::clone(&self.shields);
        let builder = WebViewBuilder::new()
            .with_bounds(bounds)
            // Page backdrop matches the theme, so a slow paint or overscroll
            // never flashes white against a dark shell.
            .with_background_color(theme_bg(&self.cfg))
            .branded()
            // wry disables DevTools unless asked; the menu row and F12 would
            // otherwise be dead air.
            .with_devtools(true)
            .with_initialization_script(&init)
            // Per-tab browser chords (Ctrl+F, F11) that never reach chrome.html.
            .with_initialization_script(PAGE_KEYS_JS)
            .with_ipc_handler(move |req: wry::http::Request<String>| {
                let _ = p_ipc.send_event(AppEvent::PageIpc {
                    tab: id,
                    msg: req.body().clone(),
                });
            })
            .with_document_title_changed_handler(move |title| {
                // A page (or the injected shortcut forwarder) may raise a shell
                // command as "B"+JSON; anything else is the real page title.
                if let Some(body) = title.strip_prefix('B') {
                    if body.starts_with('{') {
                        let _ = p_title.send_event(AppEvent::PageIpc {
                            tab: id,
                            msg: body.to_string(),
                        });
                        return;
                    }
                }
                let _ = p_title.send_event(AppEvent::Title { tab: id, title });
            })
            .with_navigation_handler(move |url: String| {
                let blocked = guard.lock().unwrap().blocked_by(&url);
                if blocked.is_none() {
                    *nav_host.lock().unwrap() = Shields::host_of(&url).unwrap_or_default();
                    let _ = p_nav.send_event(AppEvent::Navigated { tab: id, url });
                }
                blocked.is_none()
            })
            .with_new_window_req_handler(move |url, _features| {
                let _ = p_new.send_event(AppEvent::NewWindow { url });
                NewWindowResponse::Deny
            })
            // wry hands the handler the tentative destination; the shell only
            // records what started, the path is refreshed on completion.
            .with_download_started_handler(move |url, path: &mut std::path::PathBuf| {
                let _ = p_ds.send_event(AppEvent::DownloadStarted {
                    url,
                    path: path.to_string_lossy().to_string(),
                });
                true
            })
            .with_download_completed_handler(move |url, path, ok| {
                let _ = p_dd.send_event(AppEvent::DownloadDone {
                    url,
                    path: path.map(|p| p.to_string_lossy().to_string()),
                    ok,
                });
            });
        // PAGE_KEYS_JS gets the chords only when WebView2 stops intercepting.
        #[cfg(windows)]
        let builder = builder.with_browser_accelerator_keys(false);
        #[cfg(windows)]
        let builder = builder.with_environment(self.env.clone());
        match builder.build_as_child(&self.window) {
            Ok(view) => {
                #[cfg(windows)]
                {
                    install_net_filter(
                        &view,
                        id,
                        self.env.clone(),
                        Arc::clone(&doc_host),
                        Arc::clone(&self.shields),
                        proxy.clone(),
                    );
                    install_nav_sync(&view, id, Arc::clone(&self.shields), proxy.clone());
                }
                self.tabs.push(Tab {
                    id,
                    view,
                    url: initial_url.clone(),
                    doc_host,
                    title: "New Tab".into(),
                    pinned: false,
                    private,
                    zoom: init_zoom,
                    cosm_classes: Vec::new(),
                    cosm_ids: Vec::new(),
                });
                if let Some(tab) = self.tabs.iter().find(|t| t.id == id) {
                    let _ = tab.view.zoom(init_zoom);
                    if let Err(err) = tab.view.load_url(&initial_url) {
                        eprintln!("Bravest: load_url failed for tab {id}: {err}");
                    }
                }
                self.active = id;
                self.split = None;
                self.relayout();
                self.sync();
                self.remember();
                // WebView2 does not take the keyboard just because it was
                // created; without this a fresh tab swallows every chord until
                // the user clicks the page.
                if let Some(tab) = self.tabs.iter().find(|t| t.id == id) {
                    let _ = tab.view.focus();
                }
            }
            Err(err) => eprintln!("Bravest: failed to create webview: {err}"),
        }
    }

    fn close_tab(&mut self, id: u64) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let was_active = self.active == id;
        let tab = self.tabs.remove(pos);
        // Remember real pages only: internal file: pages are not worth reopening
        // and private pages must never surface in Ctrl+Shift+T.
        if !tab.private && tab.url.starts_with("http") {
            self.closed.push(tab.url.clone());
            if self.closed.len() > 25 {
                self.closed.remove(0);
            }
        }
        drop(tab);
        if self.split == Some(id) {
            self.split = None;
        }
        if self.tabs.is_empty() {
            self.split = None;
            if self.cfg.close_last_tab_exits {
                self.save();
                self.exit = true;
                return;
            }
            // Never leave the window tab-less: the last close lands on a fresh
            // New Tab instead of taking the shell down with it.
            self.open_tab(Source::Url(start_url(&self.cfg)));
            return;
        }
        if self.active == id {
            let idx = pos.min(self.tabs.len() - 1);
            self.active = self.tabs[idx].id;
        }
        // A stale partner (the new active or a removed tab) hides the pane.
        if self.split == Some(self.active) || !self.tabs.iter().any(|t| Some(t.id) == self.split) {
            self.split = None;
        }
        self.relayout();
        self.sync();
        self.remember();
        // The closed webview took keyboard focus with it; hand focus to the
        // tab that replaced it so chords keep landing (Ctrl+W chains, etc).
        if was_active {
            if let Some(tab) = self.tabs.iter().find(|t| t.id == self.active) {
                let _ = tab.view.focus();
            }
        }
    }

    fn select_tab(&mut self, id: u64) {
        if !self.tabs.iter().any(|t| t.id == id) {
            return;
        }
        self.active = id;
        if self.split == Some(id) {
            self.split = None;
        }
        self.relayout();
        self.remember();
        let _ = self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.view.focus());
        self.sync();
    }

    fn step_tab(&mut self, delta: i64) {
        if self.tabs.len() < 2 {
            return;
        }
        let pos = self
            .tabs
            .iter()
            .position(|t| t.id == self.active)
            .unwrap_or(0) as i64;
        let next = (pos + delta).rem_euclid(self.tabs.len() as i64) as usize;
        let id = self.tabs[next].id;
        self.select_tab(id);
    }

    fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == self.active)
    }

    /// Ctrl+Shift+T: the most recently closed page comes back.
    fn reopen_tab(&mut self) {
        if let Some(url) = self.closed.pop() {
            self.open_tab(Source::Url(url));
        }
    }

    fn is_bookmarked(&self, url: &str) -> bool {
        !url.is_empty() && self.cfg.bookmarks.iter().any(|b| b == url)
    }

    /// The star toggles the active page in config.json; the bookmarks bar
    /// appears and disappears with the first and last entry.
    fn toggle_bookmark(&mut self) {
        let Some(url) = self.active_tab().map(|t| t.url.clone()) else {
            return;
        };
        if !url.starts_with("http") {
            return;
        }
        match self.cfg.bookmarks.iter().position(|b| *b == url) {
            Some(pos) => {
                self.cfg.bookmarks.remove(pos);
            }
            None => self.cfg.bookmarks.push(url),
        }
        config::save(&self.cfg);
        self.relayout();
        self.sync();
    }

    fn set_tab_url(&mut self, id: u64, url: String) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            *tab.doc_host.lock().unwrap() = Shields::host_of(&url).unwrap_or_default();
            tab.cosm_classes.clear();
            tab.cosm_ids.clear();
            tab.url = url;
        }
    }

    fn navigate(&mut self, raw: &str) {
        let mut url = resolve(raw, &self.cfg.search_engine, self.cfg.search_url.as_deref());
        if self.cfg.https_only {
            if let Some(up) = net::https_upgrade(&url) {
                println!("Bravest: HTTPS-Only {url} -> {up}");
                url = up;
            }
        }
        let id = self.active;
        self.set_tab_url(id, url.clone());
        if let Some(tab) = self.tabs.iter().find(|t| t.id == id) {
            let _ = tab.view.load_url(&url);
        }
        self.sync();
        self.remember();
    }

    fn relayout(&mut self) {
        // Fullscreen drops the whole shell: chrome strip hidden, the page gets
        // every pixel the window owns.
        if self.fullscreen {
            let _ = self.chrome.set_visible(false);
        } else {
            let _ = self.chrome.set_visible(true);
            let chrome = Self::chrome_rect(&self.window, self.menu_open, self.chrome_height());
            let _ = self.chrome.set_bounds(chrome);
        }
        let s = self.window.inner_size();
        let w = s.width.max(1);
        let top = if self.fullscreen {
            0
        } else {
            (self.chrome_height() * self.window.scale_factor()) as u32
        };
        let h = s.height.max(1).saturating_sub(top).max(1);
        // Split View pairs the active tab on the left with the partner on the
        // right; each owns half the content area. Anything else hides the pane.
        let partner = self
            .split
            .filter(|id| *id != self.active && self.tabs.iter().any(|t| t.id == *id));
        let half = (w / 2).max(1);
        let rect_for = |tab_id: u64| -> Rect {
            if let Some(p) = partner {
                let (x, width) = if tab_id == p {
                    (half, w.saturating_sub(half).max(1))
                } else {
                    (0, half)
                };
                Rect {
                    position: PhysicalPosition::new(x, top).into(),
                    size: PhysicalSize::new(width, h).into(),
                }
            } else {
                Rect {
                    position: PhysicalPosition::new(0, top).into(),
                    size: PhysicalSize::new(w, h).into(),
                }
            }
        };
        let active = self.active;
        for tab in &self.tabs {
            let shown = tab.id == active || Some(tab.id) == partner;
            if shown {
                let _ = tab.view.set_bounds(rect_for(tab.id));
                let _ = tab.view.set_visible(true);
            } else {
                let _ = tab.view.set_visible(false);
            }
            #[cfg(windows)]
            {
                let level = if shown {
                    wry::MemoryUsageLevel::Normal
                } else {
                    wry::MemoryUsageLevel::Low
                };
                let _ = tab.view.set_memory_usage_level(level);
            }
        }
        // A tab created while an overlay is open lands above the chrome
        // webview in z-order and clips the panel; re-raise it here.
        #[cfg(windows)]
        if self.menu_open && !self.fullscreen {
            self.stack_chrome(true);
        }
    }

    /// F11: hide the chrome strip and hand the window to the active page.
    fn toggle_fullscreen(&mut self) {
        self.fullscreen = !self.fullscreen;
        if self.fullscreen {
            self.window
                .set_fullscreen(Some(Fullscreen::Borderless(None)));
        } else {
            self.window.set_fullscreen(None);
        }
        self.relayout();
        self.sync();
    }

    fn on_chrome(&mut self, body: &str) {
        let Ok(v) = serde_json::from_str::<Value>(body) else {
            return;
        };
        match v["cmd"].as_str().unwrap_or("") {
            // The window is undecorated, so Brave's frame is drawn by chrome.html.
            "drag" => {
                let _ = self.window.drag_window();
            }
            "resize" => {
                use tao::window::ResizeDirection as D;
                let dir = match v["dir"].as_str().unwrap_or("") {
                    "n" => D::North,
                    "s" => D::South,
                    "e" => D::East,
                    "w" => D::West,
                    "ne" => D::NorthEast,
                    "nw" => D::NorthWest,
                    "se" => D::SouthEast,
                    _ => D::SouthWest,
                };
                let _ = self.window.drag_resize_window(dir);
            }
            "minimize" => self.window.set_minimized(true),
            "maximize" => {
                #[cfg(windows)]
                {
                    let zoomed = window_zoomed(&self.window);
                    set_window_zoom(&self.window, !zoomed);
                }
                #[cfg(not(windows))]
                {
                    let now = self.window.is_maximized();
                    self.window.set_maximized(!now);
                }
            }
            "fullscreen" => self.toggle_fullscreen(),
            "close" => {
                self.save();
                self.exit = true;
            }
            "navigate" => self.navigate(v["url"].as_str().unwrap_or("")),
            "open_history" => {
                let u = history_url(&self.cfg);
                self.open_tab(Source::Url(u));
            }
            "open_bookmarks" => {
                let u = bookmarks_url(&self.cfg);
                self.open_tab(Source::Url(u));
            }
            "open_settings" => {
                let u = settings_url(&self.cfg);
                self.open_tab(Source::Url(u));
            }
            "open_downloads" => {
                let u = downloads_url(&self.cfg);
                self.open_tab(Source::Url(u));
            }
            "download_remove" => {
                let url = v["url"].as_str().unwrap_or("");
                let path = v["path"].as_str().unwrap_or("");
                self.cfg.downloads.retain(|d| {
                    !((!url.is_empty() && d.url == url) || (!path.is_empty() && d.path == path))
                });
                config::save(&self.cfg);
                self.push_downloads();
            }
            "download_clear" => {
                self.cfg.downloads.clear();
                config::save(&self.cfg);
                self.push_downloads();
            }
            "download_open" => {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    let p = v["path"].as_str().unwrap_or("").trim();
                    let mut cmd = std::process::Command::new("explorer.exe");
                    if !p.is_empty() && std::path::Path::new(p).exists() {
                        cmd.raw_arg(format!("/select,\"{p}\""));
                    } else {
                        cmd.arg(config::downloads_dir());
                    }
                    let _ = cmd.spawn();
                }
            }
            // Settings page "Clear browsing data": cookies, cache storage and the
            // disk cache on the shared WebView2 profile.
            "clear_site_data" => {
                #[cfg(windows)]
                if let Some(t) = self.active_tab() {
                    if let Ok(wv) = t.view.webview().cast::<ICoreWebView2_16>() {
                        let res = (|| -> windows::core::Result<()> {
                            let profile = unsafe { wv.Profile() }?;
                            let p2 = profile.cast::<ICoreWebView2Profile2>()?;
                            let kinds = COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES
                                | COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE
                                | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE;
                            let handler = ClearBrowsingDataCompletedHandler::create(Box::new(
                                |res: windows::core::Result<()>| -> windows::core::Result<()> {
                                    if let Err(e) = res {
                                        eprintln!("Bravest: clear browsing data failed: {e}");
                                    }
                                    Ok(())
                                },
                            ));
                            unsafe { p2.ClearBrowsingData(kinds, &handler) }
                        })();
                        if let Err(e) = res {
                            eprintln!("Bravest: clear browsing data failed: {e}");
                        }
                    }
                }
                // wry 0.58 exposes no cookie/cache clear on WKWebView or
                // WebKitGTK, so say what did not happen instead of failing mute.
                #[cfg(not(windows))]
                {
                    self.notify("clear browsing data: not supported on this platform");
                }
            }
            "clear_history" => {
                self.cfg.history.clear();
                config::save(&self.cfg);
            }
            "bookmark_remove" => {
                let url = v["url"].as_str().unwrap_or("");
                self.cfg.bookmarks.retain(|b| b != url);
                config::save(&self.cfg);
                self.relayout();
                self.sync();
            }
            "home" => {
                let url = self
                    .cfg
                    .homepage
                    .as_deref()
                    .and_then(clean_http_url)
                    .unwrap_or_else(|| start_url(&self.cfg));
                self.navigate(&url);
            }
            "set_homepage" => {
                self.cfg.homepage = clean_http_url(v["url"].as_str().unwrap_or(""));
                config::save(&self.cfg);
            }
            "toggle_bookmarks_bar" => {
                self.cfg.show_bookmarks = !self.cfg.show_bookmarks;
                config::save(&self.cfg);
                self.relayout();
                self.sync();
            }
            "set_show_bookmarks" => {
                self.cfg.show_bookmarks = v["on"].as_bool().unwrap_or(true);
                config::save(&self.cfg);
                self.relayout();
                self.sync();
            }
            "set_restore_session" => {
                self.cfg.restore_session = v["on"].as_bool().unwrap_or(true);
                config::save(&self.cfg);
            }
            "set_ntp_sites" => {
                let mut out: Vec<String> = Vec::new();
                if let Some(arr) = v["sites"].as_array() {
                    for s in arr.iter().filter_map(|x| x.as_str()).take(64) {
                        if let Some(u) = clean_http_url(s) {
                            if !out.contains(&u) {
                                out.push(u);
                                if out.len() == 12 {
                                    break;
                                }
                            }
                        }
                    }
                }
                self.cfg.ntp_sites = out;
                config::save(&self.cfg);
            }
            "reset_zoom" => {
                let z = self.cfg.default_zoom;
                self.cfg.zoom.clear();
                for t in &mut self.tabs {
                    t.zoom = z;
                    let _ = t.view.zoom(z);
                }
                config::save(&self.cfg);
                self.sync();
            }
            "set_close_last_tab_exits" => {
                self.cfg.close_last_tab_exits = v["on"].as_bool().unwrap_or(false);
                config::save(&self.cfg);
            }
            "set_default_zoom" => {
                let z = v["zoom"].as_f64().unwrap_or(1.0).clamp(0.25, 3.0);
                let z = (z * 100.0).round() / 100.0;
                self.cfg.default_zoom = z;
                for t in &mut self.tabs {
                    let host = Shields::host_of(&t.url).unwrap_or_default();
                    if !self.cfg.zoom.contains_key(&host) {
                        t.zoom = z;
                        let _ = t.view.zoom(z);
                    }
                }
                config::save(&self.cfg);
            }
            "set_search_url" => {
                let raw = v["url"].as_str().unwrap_or("").trim();
                if raw.is_empty() {
                    self.cfg.search_url = None;
                } else if raw.contains("{q}") {
                    let probe = raw.replace("{q}", "test");
                    if let Ok(u) = Url::parse(&probe) {
                        if matches!(u.scheme(), "http" | "https") && u.host_str().is_some() {
                            self.cfg.search_url = Some(raw.to_string());
                        }
                    }
                }
                config::save(&self.cfg);
            }
            "set_https_only" => {
                self.cfg.https_only = v["on"].as_bool().unwrap_or(false);
                config::save(&self.cfg);
            }
            "history_remove" => {
                let url = v["url"].as_str().unwrap_or("");
                let i = v["i"].as_u64().map(|n| n as usize).unwrap_or(usize::MAX);
                let at = if self.cfg.history.get(i).map(|u| u == url).unwrap_or(false) {
                    Some(i)
                } else {
                    self.cfg.history.iter().rposition(|u| u == url)
                };
                if let Some(pos) = at {
                    self.cfg.history.remove(pos);
                    config::save(&self.cfg);
                    self.sync();
                }
            }
            "set_search_engine" => {
                let e = v["engine"].as_str().unwrap_or("brave");
                self.cfg.search_engine = match e {
                    "google" | "duckduckgo" | "bing" => e.to_string(),
                    _ => "brave".to_string(),
                };
                config::save(&self.cfg);
            }
            "set_theme" => {
                self.cfg.theme = config::normalize_theme(v["value"].as_str().unwrap_or(""));
                config::save(&self.cfg);
                self.push_theme();
            }
            "set_accent" => {
                if let Some(hex) = config::normalize_hex(v["value"].as_str().unwrap_or("")) {
                    self.cfg.accent = hex;
                    config::save(&self.cfg);
                    self.push_theme();
                }
            }
            "set_custom_colors" => {
                let mut changed = false;
                if let Some(hex) = config::normalize_hex(v["bg"].as_str().unwrap_or("")) {
                    self.cfg.custom_bg = hex;
                    changed = true;
                }
                if let Some(hex) = config::normalize_hex(v["panel"].as_str().unwrap_or("")) {
                    self.cfg.custom_panel = hex;
                    changed = true;
                }
                if let Some(hex) = config::normalize_hex(v["fg"].as_str().unwrap_or("")) {
                    self.cfg.custom_fg = hex;
                    changed = true;
                }
                if changed {
                    config::save(&self.cfg);
                    self.push_theme();
                }
            }
            "print" => {
                #[cfg(windows)]
                if let Some(t) = self.active_tab() {
                    // WebView2 ignores page window.print(); ShowPrintUI is the
                    // only path that raises the system print dialog.
                    if let Ok(wv) = t.view.webview().cast::<ICoreWebView2_16>() {
                        if let Err(e) =
                            unsafe { wv.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_SYSTEM) }
                        {
                            eprintln!("Bravest: print dialog failed: {e}");
                        }
                    }
                }
                // WebKit's print UI is reached through the webview's own
                // window object, not through wry; no binding exists yet.
                #[cfg(not(windows))]
                {
                    self.notify("print: system print dialog is not supported on this platform");
                }
            }
            // Same panel the right-click opens, raised through the title
            // channel so it can be driven without a mouse (tests, keyboard).
            "tab_menu" => {
                let id = v["id"].as_u64().unwrap_or(self.active);
                let x = v["x"].as_i64().unwrap_or(80);
                let y = v["y"].as_i64().unwrap_or(40);
                let _ = self
                    .chrome
                    .evaluate_script(&format!("window.__tmenu && window.__tmenu({id},{x},{y})"));
            }
            // The welcome page is a page webview, so its Start button rides
            // the title channel like the chrome commands do.
            "welcome_done" => {
                let start = start_url(&self.cfg);
                let id = self.active;
                if self.tabs.iter().any(|t| t.id == id) {
                    self.set_tab_url(id, start.clone());
                    if let Some(t) = self.tabs.iter().find(|t| t.id == id) {
                        let _ = t.view.load_url(&start);
                    }
                }
                self.sync();
            }
            // Ctrl+Shift+N: a New Tab that never touches history, session,
            // zoom table or the closed stack.
            "private_tab" => {
                self.open_tab(Source::Private(private_url(&self.cfg)));
            }
            // Split View: partner tab id in `id`; without one the chord toggles
            // the next tab beside the active one.
            "split_tab" => {
                match v["id"].as_u64() {
                    Some(id) if id == self.active => self.split = None,
                    Some(id) if self.tabs.iter().any(|t| t.id == id) => {
                        self.split = if self.split == Some(id) {
                            None
                        } else {
                            Some(id)
                        };
                    }
                    Some(_) => {}
                    None => {
                        if self.split.is_some() {
                            self.split = None;
                        } else if self.tabs.len() > 1 {
                            if let Some(pos) = self.tabs.iter().position(|t| t.id == self.active) {
                                let len = self.tabs.len();
                                for step in 1..len {
                                    let candidate = self.tabs[(pos + step) % len].id;
                                    if candidate != self.active {
                                        self.split = Some(candidate);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
                self.relayout();
                self.sync();
            }
            "new_tab" => {
                let raw = v["url"].as_str().unwrap_or("");
                if raw.is_empty() {
                    self.open_tab(Source::Url(start_url(&self.cfg)));
                } else {
                    let eng = self.cfg.search_engine.clone();
                    self.open_tab(Source::Url(resolve(
                        raw,
                        &eng,
                        self.cfg.search_url.as_deref(),
                    )));
                }
            }
            "close_tab" => self.close_tab(v["id"].as_u64().unwrap_or(self.active)),
            "select_tab" => self.select_tab(v["id"].as_u64().unwrap_or(0)),
            "pin_tab" => {
                let id = v["id"].as_u64().unwrap_or(self.active);
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    t.pinned = !t.pinned;
                }
                self.sync();
                self.remember();
            }
            "duplicate_tab" => {
                let id = v["id"].as_u64().unwrap_or(self.active);
                match self.tabs.iter().find(|t| t.id == id).map(|t| t.url.clone()) {
                    Some(url) if !url.is_empty() => self.open_tab(Source::Url(url)),
                    _ => self.open_tab(Source::Url(start_url(&self.cfg))),
                }
            }
            "close_others" => {
                let keep = v["id"].as_u64().unwrap_or(self.active);
                let others: Vec<u64> = self
                    .tabs
                    .iter()
                    .filter(|t| t.id != keep)
                    .map(|t| t.id)
                    .collect();
                for id in others {
                    self.close_tab(id);
                }
                if self.tabs.iter().any(|t| t.id == keep) {
                    self.select_tab(keep);
                }
            }
            "reorder_tabs" => {
                if let Some(arr) = v["ids"].as_array() {
                    let order: Vec<u64> = arr.iter().filter_map(|x| x.as_u64()).collect();
                    let mut rest = std::mem::take(&mut self.tabs);
                    let mut next = Vec::with_capacity(rest.len());
                    for id in order {
                        if let Some(pos) = rest.iter().position(|t| t.id == id) {
                            next.push(rest.remove(pos));
                        }
                    }
                    next.extend(rest);
                    self.tabs = next;
                    self.sync();
                    self.remember();
                }
            }
            "reload_tab" => {
                let id = v["id"].as_u64().unwrap_or(self.active);
                if let Some(t) = self.tabs.iter().find(|t| t.id == id) {
                    let _ = t.view.reload();
                }
                self.sync();
            }
            "zoom_in" | "zoom_out" | "zoom_reset" => {
                let id = v["id"].as_u64().unwrap_or(self.active);
                let cmd = v["cmd"].as_str().unwrap_or("");
                let base = self.cfg.default_zoom;
                let mut host = String::new();
                let mut z = base;
                let mut persist = true;
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    t.zoom = match cmd {
                        "zoom_in" => (t.zoom * 1.1).min(3.0),
                        "zoom_out" => (t.zoom / 1.1).max(0.25),
                        _ => base,
                    };
                    z = t.zoom;
                    let _ = t.view.zoom(z);
                    host = Shields::host_of(&t.url).unwrap_or_default();
                    persist = !t.private;
                }
                // Per-host persistence: the configured default is never stored,
                // and private tabs keep their zoom out of the config table.
                if persist && !host.is_empty() {
                    if cmd == "zoom_reset" || (z - base).abs() < 0.001 {
                        self.cfg.zoom.remove(&host);
                    } else {
                        self.cfg.zoom.insert(host, z);
                    }
                    config::save(&self.cfg);
                }
            }
            "next_tab" => self.step_tab(1),
            "prev_tab" => self.step_tab(-1),
            "back" => {
                if let Some(t) = self.active_tab() {
                    let _ = t.view.go_back();
                }
                self.sync();
            }
            "forward" => {
                if let Some(t) = self.active_tab() {
                    let _ = t.view.go_forward();
                }
                self.sync();
            }
            "reload" => {
                if let Some(t) = self.active_tab() {
                    let _ = t.view.reload();
                }
                self.sync();
            }
            "stop" => {
                if let Some(t) = self.active_tab() {
                    let _ = t.view.evaluate_script("window.stop()");
                }
                self.sync();
            }
            // wry's is_devtools_open is a Windows stub, so there is nothing to
            // toggle on: WebView2 opens DevTools in its own window and owns it.
            "devtools" => {
                if let Some(t) = self.active_tab() {
                    t.view.open_devtools();
                }
            }
            "toggle_shields" => self.toggle_shields(),
            "bookmark" => self.toggle_bookmark(),
            // The menu panel is DOM inside the chrome webview, so opening it
            // means growing that webview down over the page and shrinking it
            // back when the panel closes.
            "menu_open" => {
                self.menu_open = true;
                self.relayout();
                #[cfg(windows)]
                self.stack_chrome(true);
            }
            "menu_close" => {
                self.menu_open = false;
                self.relayout();
                #[cfg(windows)]
                self.stack_chrome(false);
            }
            "quit" => {
                self.save();
                self.exit = true;
            }
            "reopen_tab" => self.reopen_tab(),
            // From a page: hand the keyboard back to the chrome strip and put
            // the caret in the omnibox. Optional "q" prefills and runs the
            // input handler so the autocomplete dropdown renders.
            "focus_omnibox" => {
                let _ = self.chrome.focus();
                let q = v["q"].as_str().unwrap_or("");
                let script = if q.is_empty() {
                    "(()=>{const a=document.getElementById('addr');if(a){a.focus();a.select();}})()"
                        .to_string()
                } else {
                    let lit = serde_json::to_string(q).unwrap_or_else(|_| "\"\"".into());
                    format!(
                        "(()=>{{const a=document.getElementById('addr');if(a){{a.value={lit};a.focus();a.select();a.dispatchEvent(new Event('input'));}}}})()"
                    )
                };
                let _ = self.chrome.evaluate_script(&script);
            }
            // chrome.html asks for a state push once its document is ready -
            // the evaluate_script calls made before that are dropped by WebView2.
            "sync" => {
                self.sync();
            }
            "shield" => self.bump_blocked(None, v["n"].as_u64()),
            // Ctrl+Shift+S from the chrome strip or a page: capture the
            // content area to %USERPROFILE%\Pictures\Bravest.
            "screenshot" => self.screenshot(),
            // Ctrl+Shift+A from a page: the tab-search overlay lives in the
            // chrome webview, so hand focus back and let it open itself.
            "tab_search" => {
                let _ = self.chrome.focus();
                let _ = self
                    .chrome
                    .evaluate_script("window.openTabSearch && window.openTabSearch()");
            }
            // Ctrl+F in a page: the find bar lives in the chrome strip, so hand
            // focus over and let it open itself.
            "focus_find" => {
                let _ = self.chrome.focus();
                let _ = self
                    .chrome
                    .evaluate_script("window.openFind && window.openFind()");
            }
            // Find bar input and stepper buttons. The query is page text, never
            // a host, so it is only length-capped; the JS side escapes it.
            "find" => {
                let q: String = v["q"].as_str().unwrap_or("").chars().take(200).collect();
                let dir = match v["dir"].as_str().unwrap_or("next") {
                    "prev" => "prev",
                    "clear" => "clear",
                    _ => "next",
                };
                let dir = if q.is_empty() { "clear" } else { dir };
                if let Some(t) = self.active_tab() {
                    let _ = t.view.evaluate_script(&find_js(&q, dir));
                }
            }
            "reader" => {
                if let Some(t) = self.active_tab() {
                    let _ = t.view.evaluate_script(READER_JS);
                }
            }
            "log" => {}
            _ => {}
        }
    }

    fn toggle_shields(&mut self) {
        let Some(host) = self
            .active_tab()
            .map(|t| t.doc_host.lock().unwrap().clone())
            .filter(|h| !h.is_empty())
        else {
            return;
        };
        let mut shields = self.shields.lock().unwrap();
        shields.toggle_for(&host);
        self.cfg.shields = shields.cfg.clone();
        let on = shields.is_enabled(&host);
        drop(shields);
        config::save(&self.cfg);
        println!(
            "Bravest: shields {} for {host}",
            if on { "on" } else { "off" }
        );
        self.push_shield_state(self.active, on);
        self.sync();
    }

    fn push_shield_css(&self, tab: u64, css: &str) {
        if let Some(t) = self.tabs.iter().find(|t| t.id == tab) {
            let lit = serde_json::to_string(css).unwrap_or_else(|_| "\"\"".into());
            let js = format!("window.__bravestApplyShields && window.__bravestApplyShields({lit})");
            if let Err(err) = t.view.evaluate_script(&js) {
                eprintln!("Bravest: shield css push failed for tab {tab}: {err}");
            }
        }
    }

    fn push_shield_state(&self, tab: u64, on: bool) {
        if let Some(t) = self.tabs.iter().find(|t| t.id == tab) {
            // Apply the stylesheet before flipping the switch: the page stores
            // it even while off, so re-enabling takes effect without a reload.
            let css = {
                let shields = self.shields.lock().unwrap();
                shields.cosmetic_css(&t.url, &t.cosm_classes, &t.cosm_ids)
            };
            self.push_shield_css(tab, &css);
            let js = format!("window.__bravestSetShields && window.__bravestSetShields({on})");
            if let Err(err) = t.view.evaluate_script(&js) {
                eprintln!("Bravest: shield state push failed for tab {tab}: {err}");
            }
        }
    }

    /// Platform stubs report through here: one line to stderr for the terminal
    /// and one `console.log` in the chrome webview, so a command that has no
    /// native path on this OS says so instead of doing nothing.
    #[cfg(not(windows))]
    fn notify(&self, msg: &str) {
        eprintln!("Bravest: {msg}");
        let lit = serde_json::to_string(msg).unwrap_or_else(|_| "\"\"".into());
        let _ = self.chrome.evaluate_script(&format!("console.log({lit})"));
    }

    fn screenshot(&self) {
        #[cfg(windows)]
        {
            let dir = config::pictures_dir();
            let skip = (self.chrome_height() * self.window.scale_factor()) as i32;
            let hwnd = self.chrome.hwnd().0;
            match shot::capture(hwnd, skip, &dir) {
                Ok(path) => println!("Bravest: screenshot saved to {}", path.display()),
                Err(e) => eprintln!("Bravest: screenshot failed: {e}"),
            }
        }
        // wry 0.58 has no viewport capture on WKWebView or WebKitGTK, and the
        // only capture path in this crate is Win32 PrintWindow.
        #[cfg(not(windows))]
        {
            self.notify("screenshot: not supported on this platform");
        }
    }

    fn on_page(&mut self, tab: u64, msg: &str) {
        let Ok(v) = serde_json::from_str::<Value>(msg) else {
            return;
        };
        // The new-tab search box and the welcome button live inside page
        // webviews, so their commands arrive here, not on the chrome channel.
        match v["cmd"].as_str().unwrap_or("") {
            "navigate" => {
                let url = resolve(
                    v["url"].as_str().unwrap_or(""),
                    &self.cfg.search_engine,
                    self.cfg.search_url.as_deref(),
                );
                if !url.is_empty() && self.tabs.iter().any(|t| t.id == tab) {
                    self.set_tab_url(tab, url.clone());
                    if let Some(t) = self.tabs.iter().find(|t| t.id == tab) {
                        let _ = t.view.load_url(&url);
                    }
                }
            }
            "welcome_done" => {
                let start = start_url(&self.cfg);
                if self.tabs.iter().any(|t| t.id == tab) {
                    self.set_tab_url(tab, start.clone());
                    if let Some(t) = self.tabs.iter().find(|t| t.id == tab) {
                        let _ = t.view.load_url(&start);
                    }
                }
            }
            // Saved-page JS reports how many requests it stopped. The count is
            // untrusted: a page can post anything here, so it is clamped and the
            // host is taken from the tab, never from the message.
            // The new-tab page asks for its quick links once its DOM is up;
            // sites come from real history, one entry per host, newest first.
            "ntp_ready" => {
                // Private tabs show the same new-tab grid with no history-derived
                // quick links: what you visited in private never surfaces here.
                let sites = if self
                    .tabs
                    .iter()
                    .find(|t| t.id == tab)
                    .map(|t| t.private)
                    .unwrap_or(false)
                {
                    Vec::new()
                } else {
                    ntp_sites(&self.cfg)
                };
                if let Some(t) = self.tabs.iter().find(|t| t.id == tab) {
                    let js = format!(
                        "window.__ntpInit && window.__ntpInit({});",
                        json!({ "sites": sites })
                    );
                    let _ = t.view.evaluate_script(&js);
                }
            }
            "shield" => self.bump_blocked(Some(tab), v["n"].as_u64()),
            // The page's DOM probe reports class/id tokens after DOMContentLoaded
            // and on mutation. Tokens only select from rules already in the
            // engine's filter list; the page URL is taken from the tab, never
            // from the message.
            "shield_cosm" => {
                let classes = clean_tokens(v.get("c"), MAX_COSM_CLASSES);
                let ids = clean_tokens(v.get("i"), MAX_COSM_IDS);
                let mut url = String::new();
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) {
                    if t.url.starts_with("http://") || t.url.starts_with("https://") {
                        t.cosm_classes = classes;
                        t.cosm_ids = ids;
                        url = t.url.clone();
                    }
                }
                if !url.is_empty() {
                    let css = {
                        let shields = self.shields.lock().unwrap();
                        match self.tabs.iter().find(|t| t.id == tab) {
                            Some(t) => shields.cosmetic_css(&url, &t.cosm_classes, &t.cosm_ids),
                            None => String::new(),
                        }
                    };
                    self.push_shield_css(tab, &css);
                }
            } // The in-page find script's tally. Untrusted: clamped, and only
            // accepted from the active tab so a background page cannot drive
            // the visible find bar.
            "find_result" => {
                if tab == self.active {
                    let count = v["count"].as_u64().unwrap_or(0).min(100_000);
                    let index = v["index"].as_u64().unwrap_or(0).min(count);
                    let _ = self.chrome.evaluate_script(&format!(
                        "window.findResult && window.findResult({count},{index});"
                    ));
                }
            } // A page webview is untrusted: it may fire navigation chords and
            // the handshakes above, settings edits only from the shell's own
            // pages. Nothing else reaches on_chrome, so a page can never
            // drive close, quit or resize.
            cmd => {
                const CHORDS: &[&str] = &[
                    "reopen_tab",
                    "tab_search",
                    "screenshot",
                    "new_tab",
                    "private_tab",
                    "split_tab",
                    "close_tab",
                    "prev_tab",
                    "next_tab",
                    "focus_omnibox",
                    "reload",
                    "devtools",
                    "back",
                    "forward",
                    "home",
                    "focus_find",
                    "reader",
                    "bookmark",
                    "toggle_bookmarks_bar",
                    "print",
                    "open_history",
                    "open_bookmarks",
                    "open_settings",
                    "open_downloads",
                    "zoom_in",
                    "zoom_out",
                    "zoom_reset",
                    "fullscreen",
                ];
                const CONFIG: &[&str] = &[
                    "set_search_engine",
                    "set_homepage",
                    "set_show_bookmarks",
                    "set_restore_session",
                    "set_ntp_sites",
                    "reset_zoom",
                    "clear_history",
                    "history_remove",
                    "bookmark_remove",
                    "set_close_last_tab_exits",
                    "set_default_zoom",
                    "set_search_url",
                    "set_https_only",
                    "set_theme",
                    "set_accent",
                    "set_custom_colors",
                    "download_remove",
                    "download_clear",
                    "download_open",
                    "clear_site_data",
                ];
                let allowed = CHORDS.contains(&cmd)
                    || (CONFIG.contains(&cmd)
                        && self
                            .tabs
                            .iter()
                            .find(|t| t.id == tab)
                            .map(|t| internal_page(&t.url))
                            .unwrap_or(false));
                if allowed {
                    self.on_chrome(msg);
                }
            }
        }
        self.sync();
    }

    /// Add a page's blocked count to the per-host tally in the toolbar.
    fn bump_blocked(&mut self, tab: Option<u64>, n: Option<u64>) {
        let n = n.unwrap_or(0).min(500);
        if n == 0 {
            return;
        }
        let host = match tab {
            Some(id) => self
                .tabs
                .iter()
                .find(|t| t.id == id)
                .and_then(|t| Shields::host_of(&t.url)),
            None => self.active_tab().and_then(|t| Shields::host_of(&t.url)),
        };
        if let Some(host) = host.filter(|h| !h.is_empty()) {
            *self.stats.entry(host).or_insert(0) += n;
        }
    }

    /// Push the resolved theme tokens to the chrome strip and every open page.
    /// Pages without the head script ignore the call; a failed evaluate in one
    /// view must not stop the rest.
    fn push_theme(&self) {
        let tokens =
            serde_json::to_string(&config::theme_tokens(&self.cfg)).unwrap_or_else(|_| "{}".into());
        let js = format!("window.__bravestApplyTheme && window.__bravestApplyTheme({tokens})");
        let _ = self.chrome.evaluate_script(&js);
        for tab in &self.tabs {
            let _ = tab.view.evaluate_script(&js);
        }
    }

    /// Re-seed an open Downloads page after the list changed. No-op when the
    /// active tab is anything else; the page also seeds itself on next open.
    fn push_downloads(&self) {
        if let Some(t) = self.active_tab() {
            if t.url.contains("downloads.html") {
                let js = format!("window.__dlRender({});", downloads_seed(&self.cfg));
                let _ = t.view.evaluate_script(&js);
            }
        }
    }

    fn sync(&self) {
        let active = self.active_tab();
        // Brave's window title is "<page title> - Brave". The frame is drawn in
        // HTML, but the taskbar and Alt+Tab read this string.
        let title = active
            .map(|t| t.title.trim().to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "New Tab".to_string());
        self.window.set_title(&format!("{title} - Bravest"));
        let host = active
            .and_then(|t| Shields::host_of(&t.url))
            .unwrap_or_default();
        let shields_on = {
            let sh = self.shields.lock().unwrap();
            if host.is_empty() {
                sh.cfg.default_on
            } else {
                sh.is_enabled(&host)
            }
        };
        let blocked = self.stats.get(&host).copied().unwrap_or(0);

        let tabs: Vec<Value> = self
            .tabs
            .iter()
            .map(|t| {
                json!({
                    "id": t.id,
                    "title": t.title,
                    "url": t.url,
                    "pinned": t.pinned,
                    "private": t.private,
                    "split": self.split == Some(t.id),
                })
            })
            .collect();

        // Always send the full list: the omnibox autocompletes from it even
        // while the bookmarks bar is hidden. Visibility rides showBookmarks.
        let bookmarks: Vec<Value> = self
            .cfg
            .bookmarks
            .iter()
            .map(|u| json!({ "label": bookmark_label(u), "url": u }))
            .collect();

        let addr = active.map(|t| display_url(&t.url)).unwrap_or_default();
        let bookmarked = active.map(|t| self.is_bookmarked(&t.url)).unwrap_or(false);
        // Tab search matches recent history too: newest first, capped.
        let history: Vec<&str> = self
            .cfg
            .history
            .iter()
            .rev()
            .take(40)
            .map(|s| s.as_str())
            .collect();

        let state = json!({
            "tabs": tabs,
            "active": self.active,
            "split": self.split,
            "addr": addr,
            "bookmarked": bookmarked,
            "bookmarks": bookmarks,
            "showBookmarks": self.cfg.show_bookmarks,
            "history": history,
            "shields": { "on": shields_on, "host": host, "blocked": blocked },
            "canBack": active.and_then(|t| t.view.can_go_back().ok()).unwrap_or(false),
            "canForward": active.and_then(|t| t.view.can_go_forward().ok()).unwrap_or(false),
            "zoom": active.map(|t| t.zoom).unwrap_or(1.0),
        });

        let js = format!("window.applyState({state});");
        {
            let mut last = self.last_push.borrow_mut();
            if *last == js {
                return;
            }
            last.clear();
            last.push_str(&js);
        }
        if let Err(e) = self.chrome.evaluate_script(&js) {
            eprintln!("Bravest: applyState push failed: {e}");
        }
    }

    /// Returns true when the shell should shut down.
    fn handle(&mut self, event: AppEvent) -> bool {
        match event {
            AppEvent::ChromeIpc(body) => self.on_chrome(&body),
            AppEvent::PageIpc { tab, msg } => self.on_page(tab, &msg),
            AppEvent::Title { tab, title } => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) {
                    t.title = title;
                }
                self.sync();
            }
            AppEvent::Navigated { tab, url } => {
                if self.tabs.iter().any(|t| t.id == tab) {
                    self.set_tab_url(tab, url.clone());
                }
                // Per-site zoom: a saved factor returns with the site, and any
                // other navigation (internal pages included) lands on the default.
                let z = Shields::host_of(&url)
                    .and_then(|h| self.cfg.zoom.get(&h).copied())
                    .unwrap_or(self.cfg.default_zoom);
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) {
                    t.zoom = z;
                    let _ = t.view.zoom(z);
                }
                // A fresh top-level load starts that host's counter over, the
                // way Brave's number is per page, not per session.
                if let Some(host) = Shields::host_of(&url) {
                    self.stats.remove(&host);
                }
                // Real page loads feed tab search's history; repeat visits
                // move to the end instead of piling duplicates. Private tabs
                // never reach the on-disk history list.
                let is_private = self
                    .tabs
                    .iter()
                    .find(|t| t.id == tab)
                    .map(|t| t.private)
                    .unwrap_or(false);
                if !is_private
                    && url.starts_with("http")
                    && self.cfg.history.last().map(|s| s.as_str()) != Some(url.as_str())
                {
                    self.cfg.history.push(url.clone());
                    if self.cfg.history.len() > 200 {
                        self.cfg.history.remove(0);
                    }
                    config::save(&self.cfg);
                }
                self.sync();
                self.remember();
            }
            AppEvent::NewWindow { url } => {
                if url.is_empty() {
                    self.open_tab(Source::Url(start_url(&self.cfg)));
                } else {
                    self.open_tab(Source::Url(url));
                }
            }
            AppEvent::NetBlocked { tab } => {
                self.bump_blocked(Some(tab), Some(1));
                self.sync();
            }
            AppEvent::PageLoaded { tab } => {
                let (on, url) = match self.tabs.iter().find(|t| t.id == tab) {
                    Some(t) => {
                        let host = t.doc_host.lock().unwrap().clone();
                        (
                            self.shields.lock().unwrap().is_enabled(&host),
                            t.url.clone(),
                        )
                    }
                    None => (true, String::new()),
                };
                self.push_shield_state(tab, on);
                // Fallback for scriptlets the document-start registration
                // missed: the wrapper's host, gate and marker checks make a
                // second evaluation harmless.
                if url.starts_with("http") {
                    let js = self.shields.lock().unwrap().injected_script(&url);
                    let body = scriptlet_wrapper(&url, &js);
                    if !body.is_empty() {
                        if let Some(t) = self.tabs.iter().find(|t| t.id == tab) {
                            if let Err(err) = t.view.evaluate_script(&body) {
                                eprintln!(
                                    "Bravest: scriptlet fallback failed for tab {tab}: {err}"
                                );
                            }
                        }
                    }
                }
                // The Navigated event can beat the webview's first document, so
                // the saved factor is re-applied once the load completes.
                let z = Shields::host_of(&url)
                    .and_then(|h| self.cfg.zoom.get(&h).copied())
                    .unwrap_or(self.cfg.default_zoom);
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) {
                    t.zoom = z;
                    let _ = t.view.zoom(z);
                }
            }
            AppEvent::DownloadStarted { url, path } => {
                // Name from the destination the browser picked; fall back to the
                // last non-empty URL path segment so a row always has a label.
                let name = std::path::Path::new(&path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .filter(|n| !n.is_empty())
                    .or_else(|| {
                        url.split(['?', '#'])
                            .next()
                            .and_then(|u| u.trim_end_matches('/').rsplit('/').next())
                            .map(|s| s.to_string())
                            .filter(|s| !s.is_empty())
                    })
                    .unwrap_or_else(|| "download".to_string());
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                self.cfg.downloads.push(config::DownloadEntry {
                    url,
                    name,
                    path,
                    ok: false,
                    ts,
                });
                if self.cfg.downloads.len() > 200 {
                    self.cfg.downloads.remove(0);
                }
                config::save(&self.cfg);
                self.push_downloads();
            }
            AppEvent::DownloadDone { url, path, ok } => {
                if let Some(d) = self.cfg.downloads.iter_mut().rev().find(|d| d.url == url) {
                    d.ok = ok;
                    if let Some(p) = path {
                        if !p.is_empty() {
                            if let Some(n) = std::path::Path::new(&p)
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .filter(|n| !n.is_empty())
                            {
                                d.name = n;
                            }
                            d.path = p;
                        }
                    }
                }
                config::save(&self.cfg);
                self.push_downloads();
            }
        }
        self.exit
    }

    fn save(&mut self) {
        #[cfg(windows)]
        let maximized = window_zoomed(&self.window);
        #[cfg(not(windows))]
        let maximized = self.window.is_maximized();
        self.cfg.maximized = maximized;
        // While maximized the reported box is the screen, not the window the
        // user will want back on restore; keep the last normal geometry.
        if !maximized {
            if let Ok(pos) = self.window.outer_position() {
                let size = self.window.inner_size();
                if size.width > 0 && size.height > 0 {
                    self.cfg.window = Some([pos.x, pos.y, size.width as i32, size.height as i32]);
                }
            }
        }
        config::save(&self.cfg);
    }

    /// Persist the open tab set on every change, the way Brave's session file
    /// does: only http(s) tabs are worth reopening, and the active index is
    /// tracked across the same filtered list.
    fn remember(&mut self) {
        let mut urls = Vec::new();
        let mut active = 0usize;
        let mut pinned = Vec::new();
        for tab in &self.tabs {
            if tab.private || !tab.url.starts_with("http") {
                continue;
            }
            if tab.id == self.active {
                active = urls.len();
            }
            if tab.pinned {
                pinned.push(tab.url.clone());
            }
            urls.push(tab.url.clone());
        }
        if self.cfg.session == urls
            && self.cfg.session_active as usize == active
            && self.cfg.pinned == pinned
        {
            return;
        }
        self.cfg.session = urls;
        self.cfg.session_active = active as u32;
        self.cfg.pinned = pinned;
        config::save(&self.cfg);
    }
}

#[cfg(windows)]
fn install_net_filter(
    view: &WebView,
    tab: u64,
    env: ICoreWebView2Environment,
    doc_host: Arc<Mutex<String>>,
    shields: Arc<Mutex<Shields>>,
    proxy: EventLoopProxy<AppEvent>,
) {
    let webview = view.webview();
    unsafe {
        if let Err(err) = webview.AddWebResourceRequestedFilter(
            &HSTRING::from("*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        ) {
            eprintln!("Bravest: AddWebResourceRequestedFilter failed for tab {tab}: {err}");
            return;
        }
    }
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_wv, args| {
        let Some(args) = args else {
            return Ok(());
        };
        let blocked = unsafe {
            let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
            args.ResourceContext(&mut ctx)?;
            let Some(kind) = resource_kind(ctx) else {
                return Ok(());
            };
            let req = args.Request()?;
            let mut pwstr = PWSTR::null();
            req.Uri(&mut pwstr)?;
            let uri = take_pwstr(pwstr);
            if !uri.starts_with("http://") && !uri.starts_with("https://") {
                return Ok(());
            }
            let host = doc_host.lock().unwrap().clone();
            let decision = shields.lock().unwrap().decide_request(&host, &uri, kind);
            if let Some(target) = decision.rewritten_url.as_deref() {
                if target != uri
                    && (target.starts_with("http://") || target.starts_with("https://"))
                {
                    let reason = HSTRING::from("Temporary Redirect");
                    let headers = HSTRING::from(format!("Location: {target}\n"));
                    let response = env.CreateWebResourceResponse(None, 307, &reason, &headers)?;
                    args.SetResponse(&response)?;
                    let _ = proxy.send_event(AppEvent::NetBlocked { tab });
                    return Ok(());
                }
            }
            if !decision.blocked {
                return Ok(());
            }
            if let Some(data) = decision.redirect.as_deref() {
                if let Some(stream) = data_url_stream(data) {
                    let mime = data
                        .strip_prefix("data:")
                        .and_then(|rest| rest.split(';').next())
                        .unwrap_or("application/octet-stream");
                    let reason = HSTRING::from("OK");
                    let headers = HSTRING::from(format!(
                        "Content-Type: {mime}\nAccess-Control-Allow-Origin: *\n"
                    ));
                    let response =
                        env.CreateWebResourceResponse(Some(&stream), 200, &reason, &headers)?;
                    args.SetResponse(&response)?;
                    let _ = proxy.send_event(AppEvent::NetBlocked { tab });
                    return Ok(());
                }
            }
            let reason = HSTRING::from("Blocked");
            let headers = HSTRING::from("");
            let response = env.CreateWebResourceResponse(None, 403, &reason, &headers)?;
            args.SetResponse(&response)?;
            true
        };
        if blocked {
            let _ = proxy.send_event(AppEvent::NetBlocked { tab });
        }
        Ok(())
    }));
    let mut token = 0i64;
    unsafe {
        if let Err(err) = webview.add_WebResourceRequested(&handler, &mut token) {
            eprintln!("Bravest: add_WebResourceRequested failed for tab {tab}: {err}");
        }
    }
}

/// WebView2 resource context to the adblock request type. The document itself
/// is judged by the navigation handler and returns `None` here.
#[cfg(windows)]
fn resource_kind(ctx: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> Option<&'static str> {
    if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
        None
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT {
        Some("script")
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET {
        Some("stylesheet")
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE {
        Some("image")
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA {
        Some("media")
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT {
        Some("font")
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
        || ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH
    {
        Some("xmlhttprequest")
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET {
        Some("websocket")
    } else {
        Some("other")
    }
}

/// Ceiling on a `$redirect` data URL payload decoded into a response body.
#[cfg(windows)]
const MAX_REDIRECT_BYTES: usize = 1024 * 1024;

/// Decode a `data:<mime>;base64,<payload>` redirect target into a memory
/// stream; refused when the payload is not base64 or over the cap.
#[cfg(windows)]
fn data_url_stream(data: &str) -> Option<IStream> {
    let (meta, payload) = data.strip_prefix("data:")?.split_once(',')?;
    if !meta.ends_with(";base64") {
        return None;
    }
    let bytes = BASE64.decode(payload.as_bytes()).ok()?;
    if bytes.len() > MAX_REDIRECT_BYTES {
        return None;
    }
    unsafe { SHCreateMemStream(Some(&bytes)) }
}

/// Wrap the engine's scriptlet bundle for document-start injection: runs only
/// on the intended host, follows the live shields gate, and fires once per
/// document so the PageLoaded fallback cannot double-apply constants.
fn scriptlet_wrapper(uri: &str, js: &str) -> String {
    if js.is_empty() {
        return String::new();
    }
    let host = Shields::host_of(uri).unwrap_or_default();
    let host_json = serde_json::to_string(&host).unwrap_or_else(|_| "\"\"".into());
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    host.hash(&mut hasher);
    js.hash(&mut hasher);
    let mark = serde_json::to_string(&format!("{host}:{:016x}", hasher.finish()))
        .unwrap_or_else(|_| "\"\"".into());
    let mut out = String::with_capacity(js.len() + 256);
    out.push_str("(function(){if(location.hostname.toLowerCase()!==");
    out.push_str(&host_json);
    out.push_str(")return;if(typeof window.__bravestShieldsGate==='function'&&!window.__bravestShieldsGate())return;if(window.__bravestScriptletMark===");
    out.push_str(&mark);
    out.push_str(")return;window.__bravestScriptletMark=");
    out.push_str(&mark);
    out.push_str(";\n");
    out.push_str(js);
    out.push_str("\n})();");
    out
}

/// Per-tab record of the document-start scriptlet registration, so a new rule
/// set replaces the old one instead of stacking scripts on the webview.
#[cfg(windows)]
#[derive(Default)]
struct ScriptletState {
    body: String,
    generation: u64,
    ids: Vec<String>,
}

#[cfg(windows)]
fn install_nav_sync(
    view: &WebView,
    tab: u64,
    shields: Arc<Mutex<Shields>>,
    proxy: EventLoopProxy<AppEvent>,
) {
    let webview = view.webview();
    let state = Arc::new(Mutex::new(ScriptletState::default()));
    let nav_wv = webview.clone();
    let script_state = Arc::clone(&state);
    let script_wv = webview.clone();
    let nav = NavigationStartingEventHandler::create(Box::new(move |_wv, args| {
        let Some(args) = args else {
            return Ok(());
        };
        let mut pwstr = PWSTR::null();
        unsafe { args.Uri(&mut pwstr) }?;
        let uri = take_pwstr(pwstr);
        if !uri.starts_with("http://") && !uri.starts_with("https://") {
            return Ok(());
        }
        let js = shields.lock().unwrap().injected_script(&uri);
        let body = scriptlet_wrapper(&uri, &js);
        let (stale, gen_id) = {
            let mut st = script_state.lock().unwrap();
            if st.body == body {
                return Ok(());
            }
            st.body = body.clone();
            st.generation = st.generation.wrapping_add(1);
            (std::mem::take(&mut st.ids), st.generation)
        };
        for id in stale {
            let id_h = HSTRING::from(id);
            if let Err(err) = unsafe { nav_wv.RemoveScriptToExecuteOnDocumentCreated(&id_h) } {
                eprintln!("Bravest: removing stale scriptlet failed for tab {tab}: {err}");
            }
        }
        if body.is_empty() {
            return Ok(());
        }
        let cb_state = Arc::clone(&script_state);
        let cb_wv = script_wv.clone();
        let completed = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
            move |ok: windows::core::Result<()>, id: String| {
                match ok {
                    Ok(()) => {
                        let mut st = cb_state.lock().unwrap();
                        if st.generation == gen_id {
                            st.ids.push(id);
                        } else {
                            drop(st);
                            let id_h = HSTRING::from(id);
                            let _ = unsafe { cb_wv.RemoveScriptToExecuteOnDocumentCreated(&id_h) };
                        }
                    }
                    Err(err) => eprintln!("Bravest: scriptlet registration failed: {err}"),
                }
                Ok(())
            },
        ));
        let body_h = HSTRING::from(body);
        if let Err(err) = unsafe { nav_wv.AddScriptToExecuteOnDocumentCreated(&body_h, &completed) }
        {
            eprintln!("Bravest: AddScriptToExecuteOnDocumentCreated failed for tab {tab}: {err}");
        }
        Ok(())
    }));
    let mut nav_token = 0i64;
    unsafe {
        if let Err(err) = webview.add_NavigationStarting(&nav, &mut nav_token) {
            eprintln!("Bravest: add_NavigationStarting failed for tab {tab}: {err}");
        }
    }
    let handler = NavigationCompletedEventHandler::create(Box::new(move |_wv, _args| {
        let _ = proxy.send_event(AppEvent::PageLoaded { tab });
        Ok(())
    }));
    let mut token = 0i64;
    unsafe {
        if let Err(err) = webview.add_NavigationCompleted(&handler, &mut token) {
            eprintln!("Bravest: add_NavigationCompleted failed for tab {tab}: {err}");
        }
    }
}

/// What the omnibox shows: Brave trims the scheme and a trailing slash, and
/// leaves the placeholder alone on internal pages.
fn display_url(url: &str) -> String {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return String::new();
    };
    rest.strip_suffix('/').unwrap_or(rest).to_string()
}

/// Bookmarks bar chip label: the host, without a leading `www.`.
fn bookmark_label(url: &str) -> String {
    Shields::host_of(url)
        .map(|h| h.strip_prefix("www.").unwrap_or(&h).to_string())
        .unwrap_or_else(|| url.to_string())
}

/// Bounds on the page's cosmetic DOM probe; mirrors the JS-side caps.
const MAX_COSM_CLASSES: usize = 400;
const MAX_COSM_IDS: usize = 200;
const MAX_COSM_TOKEN_LEN: usize = 128;

/// Strings-only, deduplicated, length-capped token list from a page message.
fn clean_tokens(v: Option<&Value>, limit: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Some(arr) = v.and_then(|v| v.as_array()) else {
        return out;
    };
    for item in arr {
        let Some(s) = item.as_str() else { continue };
        if s.is_empty()
            || s.len() > MAX_COSM_TOKEN_LEN
            || s.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            continue;
        }
        if out.iter().any(|x| x == s) {
            continue;
        }
        out.push(s.to_string());
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// Document-start shortcut forwarder for page webviews. Every tab is its own
/// WebView2 with built-in browser accelerators disabled, so chords land in the
/// DOM and ride the title channel the rest of the page-side scripts use.
/// Independent of the shields gate: keys work with Shields off.
const PAGE_KEYS_JS: &str = r#"(() => {
  if (window.__bravestKeys) return;
  window.__bravestKeys = 1;
  let seq = 0;
  const post = (m) => {
    try {
      m.seq = ++seq;
      if (window.__bravestPost) window.__bravestPost(m);
      else document.title = 'B' + JSON.stringify(m);
    } catch (e) {}
  };
  addEventListener('keydown', (e) => {
    const ctrl = e.ctrlKey || e.metaKey;
    const alt = e.altKey;
    const shift = e.shiftKey;
    const k = (e.key || '').toLowerCase();
    let m = null;
    if (e.key === 'F11') m = { cmd: 'fullscreen' };
    else if (e.key === 'F12') m = { cmd: 'devtools' };
    else if (e.key === 'F6') m = { cmd: 'focus_omnibox' };
    else if (e.key === 'F9') m = { cmd: 'reader' };
    else if (e.key === 'F5') m = { cmd: 'reload' };
    else if (alt && !ctrl && e.key === 'ArrowLeft') m = { cmd: 'back' };
    else if (alt && !ctrl && e.key === 'ArrowRight') m = { cmd: 'forward' };
    else if (alt && !ctrl && e.key === 'Home') m = { cmd: 'home' };
    else if (ctrl && !alt) {
      if (k === 'f' && !shift) m = { cmd: 'focus_find' };
      else if (k === 'r') m = { cmd: 'reload' };
      else if (k === 't') m = { cmd: shift ? 'reopen_tab' : 'new_tab' };
      else if (k === 'd') m = { cmd: 'bookmark' };
      else if (k === 'b' && shift) m = { cmd: 'toggle_bookmarks_bar' };
      else if (k === 'w') m = { cmd: 'close_tab' };
      else if (e.key === 'Tab') m = { cmd: shift ? 'prev_tab' : 'next_tab' };
      else if (k === 'l') m = { cmd: 'focus_omnibox' };
      else if (k === 'a' && shift) m = { cmd: 'tab_search' };
      else if (k === 'p' && shift) m = { cmd: 'tab_search' };
      else if (k === 'n' && shift) m = { cmd: 'private_tab' };
      else if (shift && (e.key === '|' || e.key === '\\')) m = { cmd: 'split_tab' };
      else if (k === 's' && shift) m = { cmd: 'screenshot' };
      else if (k === 'p') m = { cmd: 'print' };
      else if (k === 'h') m = { cmd: 'open_history' };
      else if (k === 'j') m = { cmd: 'open_downloads' };
      else if (k === 'o' && shift) m = { cmd: 'open_bookmarks' };
      else if (e.key === ',') m = { cmd: 'open_settings' };
      else if (e.key === '=' || e.key === '+') m = { cmd: 'zoom_in' };
      else if (e.key === '-') m = { cmd: 'zoom_out' };
      else if (e.key === '0') m = { cmd: 'zoom_reset' };
    }
    if (!m) return;
    e.preventDefault();
    e.stopPropagation();
    post(m);
  }, true);
})();"#;

/// Reader mode: rebuilds the page as one centred article and puts the original
/// body back when toggled again. Extraction is text-density based, so it works
/// on ordinary article pages and bails out silently on app shells.
const READER_JS: &str = r#"
(() => {
  const KEY = '__bravestReader';
  const off = () => {
    const saved = window[KEY];
    if (!saved) return;
    document.body.replaceWith(saved.body);
    document.documentElement.classList.remove('brv-reader');
    delete window[KEY];
  };
  if (window[KEY]) return off();
  if (!document.body) return;
  const src = document.body.cloneNode(true);
  src.querySelectorAll('script,style,noscript,svg,iframe,form,nav,aside,footer,header,[aria-hidden=true]').forEach(n => n.remove());
  let best = null, bestScore = 0;
  src.querySelectorAll('article,main,[role=main],div,section').forEach(el => {
    const text = (el.textContent || '').trim();
    if (text.length < 300) return;
    const link = Array.from(el.querySelectorAll('a')).reduce((n, a) => n + (a.textContent || '').length, 0);
    const score = text.length - link * 2;
    if (score > bestScore) { bestScore = score; best = el; }
  });
  if (!best) return;
  const title = ((src.querySelector('h1') || {}).textContent || document.title || '').trim();
  const blocks = Array.from(best.querySelectorAll('h1,h2,h3,p,li,blockquote,pre'))
    .map(n => ({ t: n.tagName.toLowerCase(), s: (n.textContent || '').replace(/\s+/g, ' ').trim() }))
    .filter(b => b.s.length > 0);
  if (blocks.length < 3) return;
  window[KEY] = { body: document.body };
  document.documentElement.classList.add('brv-reader');
  const style = document.createElement('style');
  style.textContent = `
    html.brv-reader,html.brv-reader body{background:#000 !important;color:#e8e8e8 !important}
    html.brv-reader body{margin:0 !important;padding:0 !important;font:19px/1.7 Georgia,'Iowan Old Style',serif !important}
    .brv-r{max-width:44rem;margin:0 auto;padding:56px 24px 96px}
    .brv-r h1{font-size:2.1em;line-height:1.2;margin:0 0 .6em;color:#fff}
    .brv-r h2{font-size:1.45em;margin:1.8em 0 .5em;color:#fff}
    .brv-r h3{font-size:1.2em;margin:1.6em 0 .4em;color:#fff}
    .brv-r p{margin:0 0 1.15em}
    .brv-r li{margin:0 0 .5em}
    .brv-r blockquote{margin:1.4em 0;padding:.2em 0 .2em 1.1em;border-left:3px solid #444;color:#bdbdbd}
    .brv-r pre{overflow:auto;padding:1em;background:#111;border-radius:8px;font:14px/1.5 ui-monospace,Consolas,monospace}
    .brv-x{position:fixed;top:14px;right:14px;z-index:2147483647;padding:9px 15px;border:1px solid #333;border-radius:999px;background:#141414;color:#eee;font:600 13px system-ui,sans-serif;cursor:pointer}
  `;
  const wrap = document.createElement('article');
  wrap.className = 'brv-r';
  const h = document.createElement('h1');
  h.textContent = title;
  wrap.appendChild(h);
  for (const b of blocks) {
    if (b.t === 'h1' && b.s === title) continue;
    const el = document.createElement(b.t);
    el.textContent = b.s;
    wrap.appendChild(el);
  }
  const btn = document.createElement('button');
  btn.className = 'brv-x';
  btn.textContent = 'Exit reader';
  btn.addEventListener('click', off);
  const nb = document.createElement('body');
  nb.appendChild(style);
  nb.appendChild(wrap);
  nb.appendChild(btn);
  document.body.replaceWith(nb);
})();
"#;

/// In-page find. `q` and `dir` are interpolated as JSON literals; everything
/// else is static. The match set lives in `window.__bravestFind` so stepping
/// next/prev does not rescan the DOM.
fn find_js(q: &str, dir: &str) -> String {
    let lit_q = serde_json::to_string(q).unwrap_or_else(|_| "\"\"".into());
    let lit_dir = serde_json::to_string(dir).unwrap_or_else(|_| "\"next\"".into());
    FIND_JS
        .replace("__Q__", &lit_q)
        .replace("__DIR__", &lit_dir)
}

const FIND_JS: &str = r#"(function(){
  try {
    var q = __Q__, dir = __DIR__;
    var report = function (count, index) {
      try {
        var post = window.__bravestPost || function (m) { document.title = 'B' + JSON.stringify(m); };
        post({ cmd: 'find_result', count: count, index: index });
      } catch (e) {}
    };
    var dropHighlight = function () {
      try { if (window.CSS && CSS.highlights) CSS.highlights.delete('bravest-find'); } catch (e) {}
    };
    if (!q || dir === 'clear') {
      dropHighlight();
      try {
        var s0 = window.getSelection();
        if (s0) s0.removeAllRanges();
      } catch (e) {}
      window.__bravestFind = null;
      report(0, 0);
      return;
    }

    try {
      if (!document.getElementById('bravest-find-style')) {
        var head = document.head || document.documentElement;
        if (head) {
          var style = document.createElement('style');
          style.id = 'bravest-find-style';
          style.textContent = '::highlight(bravest-find){background:rgba(255,214,10,.45);color:inherit}';
          head.appendChild(style);
        }
      }
    } catch (e) {}

    var paint = function (ranges) {
      try {
        if (!window.Highlight || !window.CSS || !CSS.highlights) return;
        if (!ranges.length) { CSS.highlights.delete('bravest-find'); return; }
        CSS.highlights.set('bravest-find', new Highlight(...ranges));
      } catch (e) {}
    };

    var MAX_MATCHES = 500;
    var scan = function (needle) {
      var out = [];
      var body = document.body;
      if (!body) return out;
      var lower = needle.toLowerCase();
      var walker = document.createTreeWalker(body, NodeFilter.SHOW_TEXT, null);
      var node;
      while ((node = walker.nextNode()) && out.length < MAX_MATCHES) {
        var parent = node.parentNode;
        if (!parent) continue;
        var tag = (parent.nodeName || '').toUpperCase();
        if (tag === 'SCRIPT' || tag === 'STYLE' || tag === 'NOSCRIPT' || tag === 'TEXTAREA') continue;
        var text = node.nodeValue || '';
        if (!text.trim()) continue;
        var hay = text.toLowerCase();
        var from = 0, at;
        while ((at = hay.indexOf(lower, from)) !== -1 && out.length < MAX_MATCHES) {
          try {
            var r = document.createRange();
            r.setStart(node, Math.min(at, text.length));
            r.setEnd(node, Math.min(at + lower.length, text.length));
            out.push(r);
          } catch (e) {}
          from = at + Math.max(1, lower.length);
        }
      }
      return out;
    };

    var st = window.__bravestFind;
    var ranges;
    if (st && st.q === q && st.ranges && st.ranges.length) {
      ranges = st.ranges;
      var n = ranges.length;
      st.idx = dir === 'prev' ? (st.idx - 1 + n) % n : (st.idx + 1) % n;
      st.count = n;
    } else {
      ranges = scan(q);
      st = window.__bravestFind = {
        q: q,
        idx: dir === 'prev' && ranges.length ? ranges.length - 1 : 0,
        count: ranges.length,
        ranges: ranges
      };
      paint(ranges);
    }

    if (!ranges.length) {
      dropHighlight();
      report(0, 0);
      return;
    }

    var idx = Math.max(0, Math.min(st.idx, ranges.length - 1));
    st.idx = idx;
    var active = ranges[idx];
    try {
      var el = active.startContainer.parentElement || active.startContainer.parentNode;
      if (el && el.scrollIntoView) {
        el.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' });
      }
    } catch (e) {}
    try {
      var sel = window.getSelection();
      if (sel) { sel.removeAllRanges(); sel.addRange(active.cloneRange()); }
    } catch (e) {}
    report(ranges.length, idx + 1);
  } catch (e) {
    try {
      var post = window.__bravestPost || function (m) { document.title = 'B' + JSON.stringify(m); };
      post({ cmd: 'find_result', count: 0, index: 0 });
    } catch (_) {}
  }
})();"#;

fn search_base(engine: &str) -> &'static str {
    match engine {
        "google" => "https://www.google.com/search?q=",
        "duckduckgo" => "https://duckduckgo.com/?q=",
        "bing" => "https://www.bing.com/search?q=",
        _ => SEARCH,
    }
}

fn resolve(raw: &str, engine: &str, custom: Option<&str>) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    if let Ok(u) = Url::parse(t) {
        if matches!(u.scheme(), "http" | "https" | "file" | "data") {
            return u.to_string();
        }
    }
    if let Some(url) = bangs::bang_url(t) {
        return url;
    }
    let looks_like_host = !t.contains(' ') && t.contains('.') && !t.starts_with('.');
    if looks_like_host {
        format!("https://{t}")
    } else {
        let encoded: String = url::form_urlencoded::byte_serialize(t.as_bytes()).collect();
        match custom {
            // A template without the placeholder is treated as broken rather
            // than prefixed to the query, which would produce a nonsense URL.
            Some(tpl) if tpl.contains("{q}") => tpl.replace("{q}", &encoded),
            _ => format!("{}{encoded}", search_base(engine)),
        }
    }
}

#[cfg(windows)]
fn window_zoomed(window: &Window) -> bool {
    use tao::platform::windows::WindowExtWindows;
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::IsZoomed(windows::Win32::Foundation::HWND(
            window.hwnd() as *mut core::ffi::c_void,
        ))
        .as_bool()
    }
}

#[cfg(windows)]
fn set_window_zoom(window: &Window, maximize: bool) {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::UI::WindowsAndMessaging::{SW_MAXIMIZE, SW_RESTORE, ShowWindow};
    unsafe {
        let _ = ShowWindow(
            windows::Win32::Foundation::HWND(window.hwnd() as *mut core::ffi::c_void),
            if maximize { SW_MAXIMIZE } else { SW_RESTORE },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_args_carry_a_bravest_user_agent() {
        let args = browser_args();
        assert!(args.starts_with(BROWSER_FLAGS), "{args}");
        #[cfg(windows)]
        {
            assert!(args.contains("--user-agent=\""), "{args}");
            // The whole point: no Edge token anywhere in the string.
            assert!(!args.contains("Edg/"), "{args}");
            assert!(webview2_major() > 100, "registry major did not parse");
            assert!(
                args.ends_with(&format!(
                    "Chrome/{}.0.0.0 Safari/537.36 Bravest/{}\"",
                    webview2_major(),
                    env!("CARGO_PKG_VERSION")
                )),
                "{args}"
            );
        }
        #[cfg(not(windows))]
        assert!(!args.contains("--user-agent"), "{args}");
    }

    #[test]
    fn search_base_defaults_to_bravest_search() {
        assert_eq!(search_base(""), SEARCH);
        assert_eq!(search_base("google"), "https://www.google.com/search?q=");
        assert_eq!(search_base("duckduckgo"), "https://duckduckgo.com/?q=");
        assert_eq!(search_base("bing"), "https://www.bing.com/search?q=");
        assert_eq!(search_base("nonsense"), SEARCH);
    }

    #[test]
    fn bookmark_label_strips_www_and_scheme() {
        assert_eq!(bookmark_label("https://www.github.com/x"), "github.com");
        assert_eq!(bookmark_label("http://127.0.0.1:8792/shot"), "127.0.0.1");
    }

    #[test]
    fn resolve_uses_custom_template_only_with_placeholder() {
        assert_eq!(
            resolve(
                "rust lang",
                "google",
                Some("https://search.example/?q={q}&src=bravest")
            ),
            "https://search.example/?q=rust+lang&src=bravest"
        );
        assert_eq!(
            resolve("rust lang", "google", Some("https://search.example/?q=")),
            "https://www.google.com/search?q=rust+lang"
        );
        assert_eq!(
            resolve("https://example.com/a b", "bing", None),
            "https://example.com/a%20b"
        );
    }

    #[test]
    fn resolve_handles_bangs_before_search_fallback() {
        assert_eq!(
            resolve("!g rust async", "brave", None),
            "https://www.google.com/search?q=rust%20async"
        );
        assert_eq!(resolve("!gh", "brave", None), "https://github.com/");
        assert_eq!(
            resolve("!GH tokio", "brave", None),
            "https://github.com/search?q=tokio"
        );
        assert_eq!(
            resolve("!zzz hello", "google", None),
            "https://www.google.com/search?q=%21zzz+hello"
        );
        assert_eq!(
            resolve("!g rust", "google", Some("https://search.example/?q={q}")),
            "https://www.google.com/search?q=rust"
        );
    }

    #[test]
    fn theme_bg_returns_opaque_theme_colour() {
        let cfg = config::Config::default();
        // Default theme is amoled: #000000 with full alpha.
        assert_eq!(theme_bg(&cfg), (0x00, 0x00, 0x00, 0xFF));
    }

    #[test]
    fn downloads_seed_is_newest_first_indexed_and_capped() {
        let entry = |name: &str, ts: u64| config::DownloadEntry {
            url: format!("https://example.com/{name}"),
            name: name.to_string(),
            path: format!("C:\\Downloads\\{name}"),
            ok: true,
            ts,
        };
        let mut cfg = config::Config::default();
        cfg.downloads.push(entry("old.bin", 1));
        cfg.downloads.push(entry("new.bin", 2));
        let rows: Vec<Value> = serde_json::from_str(&downloads_seed(&cfg)).expect("seed is json");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["name"], "new.bin");
        assert_eq!(rows[0]["url"], "https://example.com/new.bin");
        assert_eq!(rows[0]["i"], 1);
        assert_eq!(rows[1]["name"], "old.bin");
        assert_eq!(rows[1]["i"], 0);

        for n in 0..150 {
            cfg.downloads.push(entry(&format!("f{n}.bin"), 100 + n));
        }
        let capped: Vec<Value> = serde_json::from_str(&downloads_seed(&cfg)).expect("seed is json");
        assert_eq!(capped.len(), 100);
        assert_eq!(capped[0]["name"], "f149.bin");
        assert_eq!(capped[99]["name"], "f50.bin");
    }

    #[test]
    fn internal_page_recognises_downloads_page() {
        let dir = config::data_dir();
        let page = Url::from_file_path(dir.join("downloads.html"))
            .expect("file url")
            .to_string();
        assert!(internal_page(&page));
        let other = Url::from_file_path(dir.join("other.html"))
            .expect("file url")
            .to_string();
        assert!(!internal_page(&other));
        assert!(!internal_page("https://example.com/downloads.html"));
    }
}

/// One Bravest per session: a second launch brings the running window
/// forward instead of starting a rival instance on the same config file.
#[cfg(windows)]
fn existing_instance_focused() -> bool {
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM,
    };
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowTextW, IsWindowVisible, SW_RESTORE,
        SetForegroundWindow, ShowWindow,
    };
    use windows::core::{BOOL, w};

    // Held for the process lifetime; the OS releases it on exit.
    let Ok(handle) = (unsafe { CreateMutexW(None, false, w!("Local\\BravestSingleInstance")) })
    else {
        return false;
    };
    if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        // No Drop on HANDLE: leaving it open is what holds the mutex.
        let _ = handle;
        return false;
    }
    unsafe {
        let _ = CloseHandle(handle);
    }

    struct Find(HWND);
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let find = unsafe { &mut *(lparam.0 as *mut Find) };
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return BOOL(1);
        }
        let mut class = [0u16; 64];
        let cn = unsafe { GetClassNameW(hwnd, &mut class) };
        let is_main_class = cn > 0
            && "Window Class"
                .encode_utf16()
                .eq(class[..cn as usize].iter().copied());
        if !is_main_class {
            return BOOL(1);
        }
        let mut title = [0u16; 256];
        let tn = unsafe { GetWindowTextW(hwnd, &mut title) };
        let title = String::from_utf16_lossy(&title[..tn.max(0) as usize]);
        // Every Bravest window title ends with the app name, and WebView2
        // child windows are not top-level, so this hits the shell window.
        if !title.ends_with("Bravest") {
            return BOOL(1);
        }
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
        find.0 = hwnd;
        BOOL(0)
    }
    let mut find = Find(HWND::default());
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut find as *mut Find as isize)) };
    true
}

fn main() {
    #[cfg(windows)]
    if existing_instance_focused() {
        return;
    }
    let cfg = config::load();
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // with_inner_size is in logical points, so a fixed 1280 becomes 1920 physical
    // at 150% scaling and the window hangs off a 1280px screen. Size against the
    // real monitor in physical pixels.
    let mon = event_loop
        .primary_monitor()
        .map(|m| m.size())
        .unwrap_or(WinPhysical::new(1280, 800));
    let default_size = WinPhysical::new(
        mon.width.saturating_sub(48).max(640),
        mon.height.saturating_sub(72).max(400),
    );
    // Saved geometry can be stale after a monitor change or unplug, so clamp
    // the size to the current primary monitor and only honour a position that
    // still leaves enough of the frame on screen to grab it.
    let (win_size, win_pos) = match cfg.window {
        Some([x, y, w, h]) => {
            let size = WinPhysical::new(
                w.clamp(640, mon.width.max(640) as i32) as u32,
                h.clamp(400, mon.height.max(400) as i32) as u32,
            );
            let on_screen =
                x + 80 > 0 && x < mon.width as i32 - 80 && y >= -8 && y < mon.height as i32 - 40;
            (size, on_screen.then(|| PhysicalPosition::new(x, y)))
        }
        None => (default_size, None),
    };

    let mut builder = WindowBuilder::new()
        .with_title("Bravest")
        .with_inner_size(win_size)
        .with_min_inner_size(WinPhysical::new(640, 400))
        // Brave draws its own frame: tab strip + window controls live in chrome.html.
        .with_decorations(false)
        // An undecorated window that still resizes keeps a ~11px DWM frame ring.
        // It shows whatever is behind the window unless the window paints it, so
        // paint it with the tab-strip colour and the ring reads as a bezel.
        .with_background_color((0x1F, 0x1F, 0x23, 0xFF))
        // The exe carries the brand mark as a resource, but an undecorated window
        // still hands the taskbar whatever icon tao was given, which defaults
        // to the generic one. 64x64 RGBA, straight alpha, top-down.
        .with_window_icon(Some(
            Icon::from_rgba(include_bytes!("../assets/bravest.rgba").to_vec(), 64, 64)
                .expect("brand icon"),
        ));
    if let Some(pos) = win_pos {
        builder = builder.with_position(pos);
    }
    let window = builder.build(&event_loop).expect("window");

    // tao insets an undecorated window by the DWM resize frame (11px at 150%)
    // to leave room for its drop shadow; that ring is never painted, so the
    // desktop shows through it. Drop the shadow and the client fills the whole
    // rect edge to edge. Resizing still works through the RESIZABLE +
    // WM_NCHITTEST border path and chrome.html's own drag strips.
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        window.set_undecorated_shadow(false);
    }
    // tao's create path inflates undecorated windows by the hidden shadow
    // insets while the undecorated-with-shadows flag is still on, so re-apply
    // the exact restored size now that it is off; otherwise every launch
    // grows the outer window by ~22x13.
    window.set_inner_size(WinPhysical::new(win_size.width, win_size.height));

    let mut app = App::new(window, proxy, cfg);

    // Bravest always launches maximized. Startup can restore the window once
    // a second or two in (tao re-writes the frame style after the first webview
    // comes up), so the event loop re-asserts the zoom for the first seconds.
    let launch_maximize_until = std::time::Instant::now() + std::time::Duration::from_secs(8);

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::MainEventsCleared => {
                if std::time::Instant::now() < launch_maximize_until {
                    #[cfg(windows)]
                    if !window_zoomed(&app.window) {
                        set_window_zoom(&app.window, true);
                    }
                    #[cfg(not(windows))]
                    if !app.window.is_maximized() {
                        app.window.set_maximized(true);
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                app.save();
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(size),
                ..
            } => {
                // Minimising reports a 0x0 client area. Re-laying the child
                // webviews out to a 1px strip leaves them blank on restore, so
                // the resize is ignored until the window has real pixels again.
                if size.width > 0 && size.height > 0 {
                    app.relayout();
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(true),
                ..
            }
            | Event::WindowEvent {
                event: WindowEvent::ScaleFactorChanged { .. },
                ..
            } => {
                app.relayout();
                app.sync();
            }
            Event::UserEvent(ev) => {
                if app.handle(ev) {
                    *control_flow = ControlFlow::Exit;
                }
            }
            _ => {}
        }
    });
}
