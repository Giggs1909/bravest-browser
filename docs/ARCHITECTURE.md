# Architecture

Bravest 0.2.0 is one Rust crate, `bravest`, a shared `crates/bravest-core` library, and two native mobile projects that live outside the Cargo workspace. This document covers the desktop shell: its window and webviews, IPC contract, tab model, Shields pipeline, configuration and theme flow, built-in pages, installer, and CI. File paths are relative to the repository root.

## Crate layout

| Path | Role |
| --- | --- |
| `src/main.rs` | Shell binary (`bravest`): `tao` window, chrome webview, per-tab `wry` webviews, event loop, IPC handlers, Windows network/scriptlet hooks. |
| `src/shields.rs` | Shields engine wrapper around `adblock-rust`: bundled lists, cache, network decisions, cosmetic CSS, scriptlets, the injected page script. |
| `src/config.rs` | `Config` data model, JSON persistence, theme presets and CSS token generation. |
| `src/shot.rs` | Windows-only viewport capture through GDI `PrintWindow` and a hand-written PNG encoder. |
| `src/bin/setup.rs` | Second binary `bravest-setup`, the Windows installer wizard behind the `installer` feature. |
| `src/*.html` | Built-in pages compiled into the binary with `include_str!`: `chrome.html`, `start.html`, `history.html`, `bookmarks.html`, `settings.html`, `downloads.html`, `setup.html`. |
| `crates/bravest-core/` | Shared `bravest-core` rlib/cdylib/staticlib: config, Shields engine, `bangs` (`bang_url`), and a C ABI for the mobile shells. |
| `crates/bravest-core/src/bangs.rs` | `bang_url` maps `!g`, `!ddg`, `!b`, `!gh`, `!yt`, `!w`, `!r`, `!so`, `!npm`, `!crates`, `!maps`, `!image(s)` to search URLs and bare bangs to home pages. |
| `src/lists/`, `src/filters.txt`, `src/resources.json` | Bundled filter lists and the `adblock-rust` resource pack. |
| `build.rs` | On Windows, generates `<OUT_DIR>/bravest.rc` from `CARGO_PKG_VERSION` (icon `assets/bravest.ico` + `VERSIONINFO`), compiles it with `windres` and links the object via `cargo:rustc-link-arg-bins`; warns and continues when no matching-architecture object can be built. |
| `assets/` | Brand mark (`bravest-256.png`, `bravest.b64`, `bravest.rgba`, `bravest.ico`), generator `make_brand.py`, `filters.txt`. |
| `android/`, `ios/` | Native Android (Kotlin `WebView`) and iOS (SwiftUI `WKWebView`) shells with their own build notes. |

`Cargo.toml` defines `bravest` (`src/main.rs`) and `bravest-setup` (`src/bin/setup.rs`, `required-features = ["installer"]`). Release profile: `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = true`. Release builds set `windows_subsystem = "windows"`; debug builds keep the console.

## Process startup

`main` in `src/main.rs`:

1. On Windows calls `existing_instance_focused()` first. It creates the named mutex `Local\BravestSingleInstance`; if the mutex already existed it finds a visible top-level window whose title ends with `Bravest`, restores and foregrounds it, and returns `true` so the new process exits immediately. One shell process per session.
2. Loads `Config` with `config::load()`.
3. Builds the `tao` event loop and `EventLoopProxy<AppEvent>`.
4. Sizes the window from the primary monitor (`mon.width - 48` by `mon.height - 72`, floor 640x400) or from the saved `cfg.window` rectangle, clamped to the current monitor; a saved position is kept only if enough of the window stays on screen.
5. Creates an undecorated `WindowBuilder` window (title `Bravest`, minimum 640x400, background from the configured theme via `theme_bg`, 64x64 RGBA `Icon` from `assets/bravest.rgba`). On Windows calls `set_undecorated_shadow(false)` so the DWM resize ring does not show through, then re-applies the inner size.
6. Constructs `App::new` and runs the event loop.

The shell always launches maximized. For the first eight seconds the event loop re-asserts maximized state on `MainEventsCleared` (`window_zoomed`/`set_window_zoom` on Windows, `set_maximized` elsewhere) because startup can restore the window after the first webview appears. `Resized` events with a zero dimension (minimise) are ignored; non-zero resizes call `relayout`. `Focused(true)` and `ScaleFactorChanged` re-run `relayout` and `sync`. `CloseRequested` calls `save` and exits.

On Windows, `main` also calls `set_window_zoom` through `ShowWindow`; the window title is kept in the form `<page title> - Bravest` by `sync`.

## Window geometry and viewports

`App` owns the single `tao` window, one transparent chrome `WebView`, and one child `wry::WebView` per tab.

- `CHROME_H = 81.0` logical px (40px tab strip + 41px toolbar including its bottom rule). `BOOKMARK_H = 34.0` is added when `cfg.show_bookmarks` is true and `cfg.bookmarks` is non-empty. `App::chrome_height` returns the sum in logical px.
- All bounds handed to wry are physical pixels. `App::chrome_rect(window, menu_open, height)` returns the strip rectangle; when `menu_open` is true it spans the full window height so the DOM menu panel hangs over the page and the chrome webview can be raised above the page webviews with `stack_chrome` (Win32 `SetWindowPos` on Windows; a no-op elsewhere).
- `App::content_rect` is the area below the chrome strip. `relayout` applies chrome bounds and gives the active tab the content rect, hides inactive tabs, and on Windows sets the active view's `MemoryUsageLevel` to `Normal` and hidden tabs to `Low`.
- Fullscreen (`toggle_fullscreen`, F11) hides the chrome webview and gives the active tab the entire window; leaving fullscreen restores the chrome strip.

Per-tab zoom is stored on `Tab.zoom`; `AppEvent::Navigated` applies `cfg.zoom[host]` or `cfg.default_zoom` and `PageLoaded` re-applies it once the document exists. Zoom commands call `WebView::zoom` and persist the per-host map.

## Windows branding: user agent and browser args

The stock WebView2 user agent advertises `Edg/`, so the shell replaces it the way Brave replaces Chromium's token:

- `BROWSER_FLAGS` = `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --process-per-site --renderer-process-limit=4`. `wry` replaces its entire default feature string when additional args are set, so the flags repeat the defaults the built-in pages rely on.
- `browser_args()` returns `BROWSER_FLAGS`; on Windows it appends ` --user-agent="<ua>"` (quoted because the UA contains spaces).
- `user_agent()` emits `Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/<major>.0.0.0 Safari/537.36 Bravest/<crate version>`, with no `Edg/` token.
- `webview2_major()` reads `pv` from the EdgeUpdate client key `{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}` under `HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients`, then the non-WOW6432Node key, and falls back to `159` when both reads fail.

`browser_args()` is passed to both the chrome webview and every tab webview. Two facts do not change with this flag: `navigator.userAgentData` still reports Microsoft Edge, and the renderer process is `msedgewebview2.exe`. The page script injected by `Shields::init_script` exposes a positive `window.bravest = { version }` signal so pages can detect Bravest instead.

## Tabs and events

`Source` currently has one variant, `Source::Url(String)`. `Tab` holds `id`, `view`, `url`, `doc_host` (`Arc<Mutex<String>>`, the host of the current top-level document used for per-site Shields decisions), `title`, `pinned`, `zoom`, `cosm_classes`, and `cosm_ids`.

`App` holds `window`, `chrome`, Windows-only `env` (`ICoreWebView2Environment`), `tabs`, `active`, `next_id`, `shields` (`Arc<Mutex<Shields>>`), `stats` (per-host blocked-request counts), `cfg`, `proxy`, `closed` (closed URLs, newest last, capped at 25), `menu_open`, `fullscreen`, and `exit`. `AppEvent` is the single event channel:

| Variant | Source | Handling |
| --- | --- | --- |
| `ChromeIpc(String)` | Chrome webview document title `B{...}` | `on_chrome` |
| `PageIpc { tab, msg }` | Page webview IPC handler | `on_page` |
| `Title { tab, title }` | Page document title handler (anything not `B{...}`) | Updates `Tab.title`, `sync` |
| `Navigated { tab, url }` | Navigation handler after `blocked_by` allows it | Updates tab URL/host, zoom, history (cap 200), resets that host's blocked counter |
| `NewWindow { url }` | New-window request (always denied in wry) | Opens a new tab in the shell |
| `NetBlocked { tab }` | WebView2 request filter | `bump_blocked`, `sync` |
| `PageLoaded { tab }` | WebView2 `NavigationCompleted` | Pushes Shields state and scriptlet fallback, re-applies zoom |
| `DownloadStarted { url, path }` | wry download-started handler | Appends a `DownloadEntry` (cap 200), saves, `push_downloads` |
| `DownloadDone { url, path, ok }` | wry download-completed handler | Updates the matching entry, saves, `push_downloads` |

`App::handle` dispatches every variant and returns `exit`. Tab operations:

- `open_tab`: allocates an id, builds the tab webview with `with_additional_browser_args(browser_args())`, `with_devtools(true)`, Shields `init_script()`, `PAGE_KEYS_JS`, IPC and title handlers, navigation handler gated by `Shields::blocked_by`, new-window handler, and download handlers. On Windows it also sets `with_browser_accelerator_keys(false)` and `with_environment(env)`, then calls `install_net_filter` and `install_nav_sync`. The tab is pushed, focused, and made active.
- `close_tab`: remembers http(s) URLs in `closed` (max 25). Closing the last tab opens a fresh start URL, or exits when `cfg.close_last_tab_exits` is true. Focus moves to the replacement active tab.
- `select_tab`, `step_tab`, `active_tab`, `reopen_tab` (pops `closed`).
- `is_bookmarked`, `toggle_bookmark` (http(s) only; the bookmarks bar appears with the first bookmark).
- `set_tab_url`, `navigate` (resolves input through `resolve`, updates the tab and loads it).
- `remember` persists the open http(s) tabs and the active index in the filtered list as `cfg.session` / `cfg.session_active`; `save` records window geometry (not while maximized) and `cfg.maximized`.

## IPC contract

Rust to page and page to Rust both avoid wry's `postMessage` path, which does not fire reliably in this build.

- **Chrome to Rust:** `chrome.html` sets `document.title` to `'B' + JSON.stringify(message)`. The chrome webview's title handler strips `B` and forwards the JSON as `AppEvent::ChromeIpc`. `on_chrome` parses it and dispatches on `cmd`.
- **Page to Rust:** page views use `with_ipc_handler` (forwards `req.body()` as `AppEvent::PageIpc`). Helper scripts call `window.__bravestPost` when present and otherwise fall back to `document.title = 'B' + JSON.stringify(m)`, which the page title handler forwards as `PageIpc`, or as `Title` when it is not a `B{...}` command. `on_page(tab, msg)` parses the JSON.
- **Rust to page:** `sync` evaluates `window.applyState(<state>)` in the chrome webview. The state object carries `tabs` (`id`, `title`, `url`, `pinned`), `active`, `addr` (`display_url`), `bookmarked`, `bookmarks` (`label` from `bookmark_label`, `url`), `showBookmarks`, `history` (newest 40), `shields { on, host, blocked }`, `canBack`, and `canForward`.
- **Handshake commands accepted by `on_page`:** `navigate`, `welcome_done`, `ntp_ready`, `shield`, `shield_cosm`, `find_result`.

`on_page` is the trust boundary for page views. It accepts only:

- The `CHORDS` list (25 navigation/keyboard commands): `reopen_tab`, `tab_search`, `screenshot`, `new_tab`, `close_tab`, `prev_tab`, `next_tab`, `focus_omnibox`, `reload`, `devtools`, `back`, `forward`, `home`, `focus_find`, `bookmark`, `toggle_bookmarks_bar`, `print`, `open_history`, `open_bookmarks`, `open_settings`, `open_downloads`, `zoom_in`, `zoom_out`, `zoom_reset`, `fullscreen`.
- The `CONFIG` list (19 settings commands) only when the sending tab's URL satisfies `internal_page`: `set_search_engine`, `set_homepage`, `set_show_bookmarks`, `set_restore_session`, `set_ntp_sites`, `reset_zoom`, `clear_history`, `history_remove`, `bookmark_remove`, `set_close_last_tab_exits`, `set_default_zoom`, `set_search_url`, `set_theme`, `set_accent`, `set_custom_colors`, `download_remove`, `download_clear`, `download_open`, `clear_site_data`.

Anything else is dropped. Page messages never reach window controls (`close`, `minimize`, `maximize`, `resize`, `drag`) or Shields toggling directly.

Bounds on page-supplied data:

- `bump_blocked(tab, n)` clamps `n` to 500 and attributes the count to the tab's own host.
- `shield_cosm` takes class/id tokens only, via `clean_tokens` (strings only, length `MAX_COSM_TOKEN_LEN = 128`, no whitespace/control chars, deduplicated, at most `MAX_COSM_CLASSES = 400` classes and `MAX_COSM_IDS = 200` ids); the URL comes from the tab, never the message.
- `find_result` is accepted only from the active tab, with `count` clamped to 100000 and `index` to `count`.
- wry's download and navigation handlers report destinations; the shell derives a display name from the path, falling back to the last URL path segment.

`PAGE_KEYS_JS` is a document-start keydown forwarder installed in every tab. It maps F11, F12, F6, F5, Alt+Left/Right/Home and Ctrl shortcuts (`F`, `R`, `T`, `Shift+T`, `D`, `Shift+B`, `W`, `Tab`, `L`, `Shift+A`, `Shift+S`, `P`, `H`, `J`, `Shift+O`, `,`, `=`, `-`, `0`) to the chord commands above and posts them through the same channel. It is independent of the Shields gate. `find_js` builds the in-page find script from `FIND_JS`, which highlights matches with `CSS.highlights`, walks text nodes with a 500-match cap, and reports through `find_result`.

## Shields pipeline

`src/shields.rs` wraps Brave's `adblock-rust` (`adblock` crate `0.13.10`; `ADBLOCK_CRATE_VERSION` is asserted against `Cargo.lock` by a unit test).

**Lists.** `bundled_list_texts()` returns ten embedded lists in application order: `brave-firstparty.txt`, `brave-firstparty-regional.txt`, `brave-firstparty-cname.txt`, `brave-specific.txt`, `brave-cookie-specific.txt`, `brave-unbreak.txt`, `easylist.txt`, `easyprivacy.txt`, `ublock-filters.txt`, and the project's `filters.txt` last so its exceptions win. `config::user_lists()` appends user `.txt` files from `%APPDATA%\Bravest\filters\` after the bundled lists.

**Engine construction and cache.** `Shields::new` builds `FilterSet::new(false)`, adds every source with `ParseOptions::default`, and calls `finish`, which parses `src/resources.json` and installs it with `engine.use_resources` (a parse failure logs and leaves blocking/cosmetics working). `Shields::new_cached` is what `App::new` calls with `shields-cache.bin` in `config::data_dir()`. Cache layout: 8-byte magic `CACHE_MAGIC` (`BRVSHDC1`), 8-byte key from `cache_key` (FNV-1a over `ADBLOCK_CRATE_VERSION`, the source count, and length-delimited source texts), then the serialized engine (`Engine::serialize`, restored with `Engine::deserialize`). A missing, stale, or corrupt cache rebuilds the engine and rewrites the file through `write_cache_atomically` (temp sibling plus rename; `CACHE_PREFIX_LEN` covers the header).

**Per-site state.** `ShieldsConfig { default_on, disabled_hosts }`. `Shields::is_enabled(host)` returns false when `host` equals or is a subdomain of an entry in `disabled_hosts`, otherwise `default_on`. `toggle_for` adds or removes the host. `Shields::host_of` lowercases the URL host.

**Network decisions.** `blocked_by(url)` is the top-level navigation gate: `Request::new(url, url, "main_frame", "GET")` and `check_network_request(...).should_block()`; it returns the blocked host name. `decide_request(doc_host, url, kind)` handles subresources: sites with Shields off and non-http(s) URLs return the default `NetDecision`; otherwise it builds a `Request` with source `https://{doc_host}/` and returns `NetDecision { blocked, redirect, rewritten_url }`.

**Windows network interception.** `install_net_filter` registers `AddWebResourceRequestedFilter("*", COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)` and attaches a `WebResourceRequestedEventHandler`. `resource_kind` ignores the document context (top-level loads are judged by `blocked_by`) and maps WebView2 contexts to adblock types: `script`, `stylesheet`, `image`, `media`, `font`, `xmlhttprequest` (XHR and fetch), `websocket`, `other`. For each http(s) request it consults `decide_request` with the tab's `doc_host`:

- `rewritten_url` (e.g. `$removeparam`): answered with a `307 Temporary Redirect` and a `Location` header; emits `NetBlocked`.
- `blocked` with a `redirect` data URL: `data_url_stream` decodes `data:<mime>;base64,<payload>` into a memory stream, refused unless the payload is base64 and at most `MAX_REDIRECT_BYTES` (1 MiB); answered `200 OK` with `Content-Type: <mime>` and `Access-Control-Allow-Origin: *`; emits `NetBlocked`.
- `blocked` without a usable redirect: `403 Blocked` with no body; emits `NetBlocked`.
- Otherwise the request is left alone.

**Scriptlets and cosmetic CSS on all desktop backends.**

- `injected_script(page_url)` returns `url_cosmetic_resources(page_url).injected_script` for enabled http(s) hosts, or empty when it exceeds `MAX_SCRIPT_BYTES` (256 KiB). `scriptlet_wrapper(uri, js)` wraps the bundle so it runs only when `location.hostname` matches, `window.__bravestShieldsGate()` is open, and a per-host+hash marker (`__bravestScriptletMark`) has not already run in this document. On Windows `install_nav_sync` registers the wrapper at document start via `AddScriptToExecuteOnDocumentCreated` on every `NavigationStarting`, replacing stale registrations through `ScriptletState { body, generation, ids }` (removes previous ids when the body changes; a late completion from an older generation removes its own id). `NavigationCompleted` emits `PageLoaded`, which reapplies the wrapper as a fallback on all platforms.
- `cosmetic_css(page_url, classes, ids)` returns CSS for enabled http(s) hosts: `url_cosmetic_resources` hide selectors plus `hidden_class_id_selectors(classes, ids, &exceptions)` unless `generichide`, deduplicated, joined into one `{display:none !important}` rule capped at `MAX_SELECTORS` (2048) and `MAX_CSS_BYTES` (512 KiB), followed by procedural rules that `as_css()` can express, also under `MAX_CSS_BYTES`.
- `INIT_JS`, injected at document start by `Shields::init_script`, bakes the current `ShieldsConfig` (and `__BRAVEST_VERSION__`) into the page. It creates and observes `<style id="__brave_shields">`, waits for the Shields gate, probes page DOM class/id tokens (caps `MAX_ELEMENTS = 3000`, `MAX_CLASSES = 400`, `MAX_IDS = 200`, `MAX_TOKEN = 128`), and posts `shield_cosm` to Rust. Rust recomputes `cosmetic_css` and pushes it back with `push_shield_css` (`window.__bravestApplyShields(css)`); `push_shield_state` sends `window.__bravestSetShields(on)`.
- `bump_blocked` accumulates blocked counts from `NetBlocked` and `shield` messages into `App.stats` per host; `sync` publishes the active host's count.

Platform reach in 0.2.0:

| Layer | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Top-level navigation `blocked_by` | yes | yes | yes |
| Subresource network blocking / rewrites (`install_net_filter`) | yes (WebView2) | no | no |
| Cosmetic CSS | yes | yes | yes |
| Scriptlets (`##+js`) | yes (document-start + `PageLoaded` fallback) | `PageLoaded` fallback | `PageLoaded` fallback |
| Per-site toggle | all layers | cosmetic + scriptlets | cosmetic + scriptlets |

wry 0.58 exposes no subresource request interception on WKWebView or WebKitGTK, which is why macOS and Linux stop at top-level checks and cosmetic/scriptlet layers. Android and iOS do not link Shields in 0.1.0.

## Configuration and themes

`Config` in `src/config.rs` is serialized as pretty JSON. Fields: `shields: ShieldsConfig`, `homepage: Option<String>`, `history: Vec<String>`, `bookmarks: Vec<String>`, `search_engine: String`, `welcomed: bool`, `session: Vec<String>`, `session_active: u32`, `zoom: HashMap<String, f64>`, `pinned: Vec<String>`, `show_bookmarks: bool`, `restore_session: bool`, `ntp_sites: Vec<String>`, `window: Option<[i32; 4]>`, `maximized: bool`, `close_last_tab_exits: bool`, `default_zoom: f64`, `search_url: Option<String>`, `downloads: Vec<DownloadEntry>`, `theme: String`, `accent: String`, `custom_bg: String`, `custom_panel: String`, `custom_fg: String`. `DownloadEntry` holds `url`, `name`, `path`, `ok`, `ts`.

Storage paths:

- `data_dir()` = `%APPDATA%\Bravest` (migrating `%APPDATA%\brave-rs` when present); on other platforms the platform config directory.
- `config.json` inside it, loaded by `load()` (missing/invalid fields fall back to defaults) and written by `save`.
- `pictures_dir()` for screenshots, `downloads_dir()` for downloads, `filters\*.txt` read by `user_lists()`.

Search resolution (`resolve`): trim; an absolute `http`/`https`/`file`/`data` URL passes through; a leading `!bang` resolves through `bravest_core::bangs::bang_url` before any search; a space-free token containing `.` becomes `https://<token>`; anything else is URL-encoded and substituted into a custom `search_url` only when it contains `{q}`, otherwise prefixed with `search_base(engine)`: `brave` → `SEARCH` (`https://search.brave.com/search?q=`), `google`, `duckduckgo`, `bing`; unknown engines fall back to Brave.

Theme flow: `normalize_hex` accepts only `#rrggbb`; `normalize_theme` accepts `amoled` (default), `graphite`, `midnight`, `nord`, `light`, `custom`; `theme_tokens(cfg)` derives the full token set (`bg`, `panel`, `strip`, `frame`, `omni`, `line`, `fg`, `dim`, `hover`, `press`, `focus`, `accent`, `scheme`) from the preset or the three `custom_*` colours, with borders, dim text, hover and pressed states mixed automatically (mixing and luminance helpers). A white accent on a light surface is swapped to `#0a84ff`. `push_theme` serializes the tokens and evaluates `window.__bravestApplyTheme(tokens)` in the chrome webview and every tab; built-in pages are pre-themed by `themed(html, cfg)` replacing `__THEME_TOKENS__` before load.

## Built-in pages

Every internal page is embedded (`CHROME_HTML`, `START_HTML`, `HISTORY_HTML`, `BOOKMARKS_HTML`, `SETTINGS_HTML`, `DOWNLOADS_HTML`, `WELCOME_HTML`) and materialized once into `data_dir()` by `page_url(name, html)` (written atomically, then loaded as a `file://` URL). `themed` injects theme tokens; `chrome.html` also receives `__LION__` from the base64 `LION`. `internal_page(url)` decides whether a tab is one of the shell's own `file:` pages, which is what unlocks the `CONFIG` allowlist.

- `start_url(cfg)` → `cfg.homepage` when set, otherwise the built-in new-tab page. `ntp_sites(cfg)` supplies the quick links: explicit `cfg.ntp_sites` entries, or when empty up to six most recent distinct hosts from history, each with a 128-byte tag; the page requests them with `ntp_ready`.
- `history_url(cfg)`, `bookmarks_url(cfg)`, `downloads_url(cfg)`, and `settings_url(cfg)` build their pages on demand; `downloads_seed(cfg)` serializes download rows newest-first, capped at 100, with index `i`; `push_downloads` re-seeds an open downloads page after a change. `clean_http_url` validates user-entered homepage/site URLs.
- `display_url(url)` strips the scheme and a trailing slash for the omnibox (empty for internal pages). `bookmark_label(url)` shows the host without a leading `www.`.
- The welcome page (`WELCOME_HTML`) is shown once on first run (`cfg.welcomed`), then `welcome_done` navigates the tab to `start_url`. Session restore (`cfg.restore_session`) reopens `cfg.session` tabs and selects `cfg.session_active`; otherwise startup opens `start_url`.
- `toggle_shields` flips `Shields::toggle_for(host)`, saves config, pushes state, and syncs.

## Screenshot

`src/shot.rs` is `#[cfg(windows)]` only. `capture(hwnd, skip, dir)` finds the top-level ancestor of the webview handle, reads window/client rectangles, captures the client area with GDI `PrintWindow` (with `PW_RENDERFULLCONTENT`), crops off the `skip` pixel rows occupied by the chrome strip, and writes a PNG with the hand-rolled encoder (`write_png`, `write_chunk`, `crc32`, `adler32`) into `config::pictures_dir()`. On macOS/Linux `App::screenshot` calls `notify("screenshot: not supported on this platform")`, which logs to stderr and the chrome console. The same `notify` path reports other commands with no native implementation on those platforms.

## Windows installer (`bravest-setup`)

`src/bin/setup.rs` compiles under the `installer` feature because it embeds `../../installer/payload/bravest.exe` via `PAYLOAD = include_bytes!` (that directory is gitignored and must be populated with the release `bravest.exe` first). Constants: `VERSION = "159.1.101.63"` (the Add/Remove Programs display version, independent of the crate version), `SETUP_HTML = include_str!("../setup.html")`, `LION_PNG = include_bytes!("../../assets/bravest-256.png")`, `COPY_CHUNK = 64 * 1024`.

Wizard flow: `page_url` builds the data/file page from `SETUP_HTML` with `js_str`/`html_escape`; `local_appdata`/`roaming_appdata` resolve `%LOCALAPPDATA%`/`%APPDATA%`; `install_dir` = `%LOCALAPPDATA%\Bravest\Application`; `pick_folder` uses the Win32 folder picker; `install` runs in phases (`Phase`) marshalled to the UI via `Msg`: `write_payload` copies `PAYLOAD` in `COPY_CHUNK` chunks to `app_exe(dir)` (`bravest.exe`), `setup_copy(dir)` copies the installer to `bravest-setup.exe`, `create_shortcut` writes Start Menu (`start_menu_lnk`) and desktop (`desktop_lnk`) `.lnk` files through PowerShell `WScript.Shell`, `write_registry` adds values under `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Bravest` (`uninstall_key`) including `UninstallString "<dir>\bravest-setup.exe" --uninstall`, `DisplayVersion VERSION`, `EstimatedSize`. `launch_app` starts the installed executable. With `--uninstall`, `uninstall` reads `uninstall_target` from the registry (or defaults), removes shortcuts and registry entries, and deletes the install directory. The installer never touches Brave browser data. Non-Windows `main() {}` compiles to an empty stub.

## CI workflows

- `.github/workflows/release.yml` (desktop): triggered by tags `v*`, pushes to `master` touching `src/**`, `Cargo.toml`, `Cargo.lock`, `build.rs`, `assets/**`, or the workflow file, and `workflow_dispatch`. Top-level `permissions: contents: read`. `version` resolves the version from a `v*` tag or falls back to `Cargo.toml`. Six native lanes (no `--target`, no cross builds): `windows-x64` (`windows-latest`), `windows-arm64` (`windows-11-arm`), `macos-arm64` (`macos-latest`), `macos-x64` (`macos-15-intel`), `linux-x64` (`ubuntu-24.04`), `linux-arm64` (`ubuntu-24.04-arm`). Windows stages `Bravest.exe`, a `README.txt`, copies the exe to `installer/payload/bravest.exe`, builds `bravest-setup` with `--features installer`, and uploads `bravest-<ver>-<lane>.zip`, `bravest-<ver>-<lane>-setup.exe`, and `SHA256SUMS-<lane>.txt` (artifacts `<lane>-zip`, `<lane>-setup`). macOS hand-assembles `Bravest.app` (bundle id `dev.bravest.browser`, `AppIcon.png`, `Info.plist`), Developer ID signs and notarizes when `MACOS_CERT_P12` is present, otherwise ad-hoc signs, and uploads `.dmg`, `.zip`, checksums (artifact `<lane>`). Linux builds `tar.gz` and a hand-rolled `.deb` (Depends `libwebkit2gtk-4.1-0, libgtk-3-0`; `postinst`/`postrm` refresh desktop/icon caches), plus checksums (artifact `<lane>`). The `release` job (tags only, `needs: [version, windows, macos, linux]`, `contents: write`) publishes with `softprops/action-gh-release@v2`, generated release notes, an asset table, and notes that Windows artifacts and any macOS build without a configured certificate are unsigned.
- `.github/workflows/mobile.yml`: triggers on `master` pushes touching `android/**`, `ios/**`, or the workflow, on `v*` tags, and `workflow_dispatch`; read-only default permissions and a non-cancelling concurrency group. `android` (`ubuntu-latest`, JDK 17, SDK 36/build-tools 36.0.0, Gradle 9.9.4) runs `assembleRelease bundleRelease`, verifies the APK with `apksigner`, uploads `bravest-android` (`.apk`, `.aab`). `ios` (`macos-latest`, XcodeGen) builds the simulator app, zips it as `bravest-ios-simulator`, and runs an unsigned `xcodebuild archive` as a compile check. The tag-only `release` job attaches the Android APK with `action-gh-release@v2` and documents signing status.

## Mobile shells

`android/` is a Kotlin app (`dev.bravest.browser`, `compileSdk 36`, `minSdk 26`, `versionName 0.1.0`) with a multi-tab `WebView`, downloads through `DownloadManager`, and an AMOLED home screen. `ios/` is a SwiftUI `WKWebView` app (`dev.bravest.browser`, iOS 17.0, XcodeGen `project.yml`, Swift 5.9) with a single web view and a native AMOLED home screen. Neither links the Shields engine in 0.1.0; build, signing, and CI details live in `android/README.md` and `ios/README.md`.

## Tests

`cargo test --workspace` runs 48 unit tests: 39 in `crates/bravest-core` (4 in `bangs.rs`, 10 in `config.rs`, 3 in `ffi.rs`, 4 in `net.rs`, 18 in `shields.rs`) and 9 in the desktop binary (8 in `src/main.rs`, 1 in `src/shot.rs`):

- `crates/bravest-core/src/bangs.rs` (4): bang names are case-insensitive, bare bangs open the site home, known bangs search with a percent-encoded query, non-bangs and unknown names return `None`.
- `crates/bravest-core/src/config.rs` (10): AMOLED tokens are pure black, custom light background swaps white accent for system blue, defaults carry theme fields, `https_only` defaults off and survives a round-trip, invalid theme falls back to AMOLED, invalid values normalise to defaults, light preset substitutes only the white accent, `normalize_hex` accepts only six-digit hex, `normalize_theme` falls back to AMOLED, serde fills missing theme fields and round-trips.
- `crates/bravest-core/src/ffi.rs` (3): null inputs fall back to defaults, theme tokens resolve a named theme, version crosses the boundary.
- `crates/bravest-core/src/net.rs` (4): exempts hosts without certificates, leaves HTTPS and other schemes alone, upgrades plain HTTP, userinfo and port do not hide the host.
- `crates/bravest-core/src/shields.rs` (18): engine blocks listed hosts, per-site toggle, subresource matching, allow exceptions, disabled document host, host-specific cosmetic CSS, generic class/id respect for `generichide`, empty CSS when disabled, procedural CSS, invalid selector rejection, scriptlet resolution, redirect data URLs by kind, `$removeparam` rewrite, bundled list size over 5 MB, bundled lists block ads but not benign sites, cache key matches `Cargo.lock`, cache round-trip with rebuild on stale/corrupt input, disabled host gets no scriptlet or rewrite.
- `src/main.rs` (8): `browser_args_carry_a_bravest_user_agent`, `search_base_defaults_to_bravest_search`, `theme_bg_returns_opaque_theme_colour`, `bookmark_label_strips_www_and_scheme`, `resolve_uses_custom_template_only_with_placeholder`, `resolve_handles_bangs_before_search_fallback`, `downloads_seed_is_newest_first_indexed_and_capped`, `internal_page_recognises_downloads_page`.
- `src/shot.rs` (1): `png_framing_is_valid` (the PNG framing test).
