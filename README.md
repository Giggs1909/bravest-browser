<div align="center">
<img src="assets/bravest-256.png" alt="Bravest mark" width="128" height="128">
<h1>Bravest</h1>
<p><strong>A Brave-style browser shell in Rust.</strong> One <code>tao</code> window, <code>wry</code> child webviews, an <code>adblock-rust</code> Shields engine, and native Android and iOS shells.</p>

[![Release workflow](https://img.shields.io/github/actions/workflow/status/Giggs1909/bravest-browser/release.yml?branch=master&style=for-the-badge&logo=githubactions&logoColor=white&label=release)](https://github.com/Giggs1909/bravest-browser/actions/workflows/release.yml)
[![Mobile workflow](https://img.shields.io/github/actions/workflow/status/Giggs1909/bravest-browser/mobile.yml?branch=master&style=for-the-badge&logo=githubactions&logoColor=white&label=mobile)](https://github.com/Giggs1909/bravest-browser/actions/workflows/mobile.yml)
[![Latest release](https://img.shields.io/github/v/release/Giggs1909/bravest-browser?style=for-the-badge&logo=github&logoColor=white&label=release)](https://github.com/Giggs1909/bravest-browser/releases/latest)
[![Total downloads](https://img.shields.io/github/downloads/Giggs1909/bravest-browser/total?style=for-the-badge&logo=github&logoColor=white&label=downloads)](https://github.com/Giggs1909/bravest-browser/releases)
[![License](https://img.shields.io/github/license/Giggs1909/bravest-browser?style=for-the-badge&label=license)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.100.1-orange?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)

[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android%20%7C%20iOS-2f81f7?style=flat-square)](#feature-matrix)
[![Stars](https://img.shields.io/github/stars/Giggs1909/bravest-browser?style=flat-square&logo=github&label=stars)](https://github.com/Giggs1909/bravest-browser/stargazers)
[![Issues](https://img.shields.io/github/issues/Giggs1909/bravest-browser?style=flat-square&logo=github&label=issues)](https://github.com/Giggs1909/bravest-browser/issues)
[![Last commit](https://img.shields.io/github/last-commit/Giggs1909/bravest-browser?style=flat-square&logo=github&label=last%20commit)](https://github.com/Giggs1909/bravest-browser/commits/master)
[![Repo size](https://img.shields.io/github/repo-size/Giggs1909/bravest-browser?style=flat-square&logo=github&label=repo%20size)](https://github.com/Giggs1909/bravest-browser)

</div>

Bravest is a desktop browser shell written in Rust around [`tao`](https://github.com/tauri-apps/tao) and [`wry`](https://github.com/tauri-apps/wry): a single native window hosts a transparent chrome strip and one child webview per tab, rendering with WebView2 on Windows, WKWebView on macOS, and WebKitGTK on Linux. The same repository ships separate native mobile shells: a Kotlin `WebView` app for Android and a SwiftUI `WKWebView` app for iOS, both with an AMOLED-black home screen. Shields runs Brave's [`adblock-rust`](https://github.com/brave/adblock-rust) engine over bundled Brave, EasyList, EasyPrivacy, and uBlock Origin filter lists; network-level request blocking is wired through WebView2 on Windows, while the cosmetic-hiding and scriptlet layers run on all three desktop backends. Settings live in one hand-editable JSON file, and the whole desktop build is three Cargo commands.

On Windows the Chromium engine arrives as WebView2 — the Chromium Blink/V8 runtime inside Microsoft's WebView2 — the same way Brave's engine arrives as Chromium: the Edge-branded surfaces (Collections, Sidebar, Shopping, Copilot, Edge autofill and read-aloud) are disabled at the command line, the `Edg/` token is stripped from the user agent, and `navigator.userAgentData` reports `Bravest` instead of `Microsoft Edge`.

## Feature matrix

| Feature | Windows | macOS | Linux | Android | iOS |
| --- | :---: | :---: | :---: | :---: | :---: |
| Private tabs | ✅ | ✅ | ✅ | — | — |
| Split View | ✅ | ✅ | ✅ | — | — |
| Per-site Shields panel | ✅ | ✅ | ✅ | — | — |
| Tabs | ✅ | ✅ | ✅ | ✅ | — |
| Tab search | ✅ | ✅ | ✅ | — | — |
| Command palette (tabs + history + commands) | ✅ | ✅ | ✅ | — | — |
| Drag to reorder tabs | ✅ | ✅ | ✅ | — | — |
| Pinned tabs | ✅ | ✅ | ✅ | — | — |
| Omnibox autocomplete | ✅ | ✅ | ✅ | — | — |
| Bang shortcuts (`!g`, `!ddg`, `!gh`, `!yt`, …) | ✅ | ✅ | ✅ | — | — |
| Keyboard shortcuts overlay | ✅ | ✅ | ✅ | — | — |
| Bookmarks | ✅ | ✅ | ✅ | — | — |
| History | ✅ | ✅ | ✅ | — | — |
| Downloads | ✅ | ✅ | ✅ | ✅ | — |
| Find in page | ✅ | ✅ | ✅ | — | — |
| Reader mode | ✅ | ✅ | ✅ | — | — |
| HTTPS-Only mode | ✅ | ✅ | ✅ | — | — |
| Zoom (default and per-site) | ✅ | ✅ | ✅ | — | — |
| DevTools | ✅ | ✅ | ✅ | — | — |
| Themes (six presets) | ✅ | ✅ | ✅ | — | — |
| Custom accent and colors | ✅ | ✅ | ✅ | — | — |
| Ad blocking — network requests | ✅ | — | — | — | — |
| Ad blocking — cosmetic hiding | ✅ | ✅ | ✅ | — | — |
| Scriptlets (`##+js`, `$redirect`) | ✅ | ✅ | ✅ | — | — |
| Per-site Shields toggle | ✅ | ⚠️ | ⚠️ | — | — |
| Session restore | ✅ | ✅ | ✅ | — | — |
| Screenshot | ✅ | — | — | — | — |
| Print | ✅ | — | — | — | — |

`✅` shipped and wired · `⚠️` partial · `—` not in 0.2.0

- Shields network-request blocking hooks WebView2 on Windows only. On macOS and Linux the same `adblock-rust` engine still supplies cosmetic hiding and scriptlets, and top-level navigations still pass through `blocked_by`; wry 0.58 exposes no subresource request interception on `WKWebView` or `WebKitGTK`, so the per-site Shields toggle there switches the cosmetic and scriptlet layer only.
- Android and iOS do not wire the Shields engine in 0.1.0. Android ships a multi-tab WebView shell with downloads through `DownloadManager`; iOS ships a single `WKWebView` with the native AMOLED home screen.
- On Windows, requests send `Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/<major>.0.0.0 Safari/537.36 Bravest/0.2.0` with no `Edg/` token; `<major>` is read from the installed WebView2 runtime (falling back to `159`). Every `msEdge*` WebView2 feature flag is disabled and `navigator.userAgentData` is overridden to report `Bravest`, so no site is served the Edge identity. The renderer process is still `msedgewebview2.exe`, because that is the runtime Bravest ships on.

## Fully customizable

Every option is stored in `%APPDATA%\Bravest\config.json` as pretty-printed JSON and can be edited by hand with the browser closed.

- **Themes** — six presets: `amoled` (default, pure black), `graphite`, `midnight`, `nord`, `light`, and `custom`.
- **Accent** — any `#rrggbb` value. A white accent on a bright surface is swapped to `#0a84ff` so it stays visible.
- **Custom theme colors** — `custom_bg`, `custom_panel`, `custom_fg`; borders, dim text, hover, and pressed states are mixed from them automatically.
- **Search** — `brave` (default), `google`, `duckduckgo`, `bing`, or a custom URL template containing `{q}`.
- **Homepage and New Tab** — `homepage` URL, plus `ntp_sites` tiles (empty falls back to the six most recent hosts in history).
- **Chrome** — bookmarks bar on/off (`show_bookmarks`), session restore on/off (`restore_session`), quit when the last tab closes (`close_last_tab_exits`).
- **Zoom** — `default_zoom` for every site plus a per-host `zoom` map; a site's saved zoom is applied on navigation.
- **Shields** — `shields.default_on` and `shields.disabled_hosts` for per-site toggles, plus your own `.txt` filter lists in `%APPDATA%\Bravest\filters\`.

```json
{
  "theme": "amoled",
  "accent": "#ffffff",
  "custom_bg": "#000000",
  "custom_panel": "#0d0d0d",
  "custom_fg": "#ffffff",
  "search_engine": "brave",
  "search_url": null,
  "homepage": null,
  "ntp_sites": [],
  "show_bookmarks": true,
  "restore_session": true,
  "close_last_tab_exits": false,
  "default_zoom": 1.0,
  "zoom": {},
  "shields": { "default_on": true, "disabled_hosts": [] }
}
```

## Keyboard

Chords work from the chrome and from a page, because `PAGE_KEYS_JS` is installed as a document-start script in every webview.

| Chord | Action | Chord | Action |
| --- | --- | --- | --- |
| `Ctrl+T` | New tab | `Ctrl+W` | Close tab |
| `Ctrl+R` / `F5` | Reload | `Ctrl+Shift+T` | Reopen closed tab |
| `Ctrl+Tab` | Next tab | `Ctrl+Shift+Tab` | Previous tab |
| `Ctrl+L` / `F6` | Focus address bar | `Alt+←` / `Alt+→` | Back / forward |
| `Alt+Home` | Homepage | `Ctrl+D` | Bookmark this page |
| `Ctrl+F` | Find in page | `Ctrl+P` | Print |
| `Ctrl+H` | History | `Ctrl+J` | Downloads |
| `Ctrl+Shift+O` | Bookmarks | `Ctrl+Shift+B` | Bookmarks bar |
| `Ctrl+,` | Settings | `Ctrl+Shift+S` | Screenshot |
| `Ctrl+=` / `Ctrl+-` | Zoom in / out | `Ctrl+0` | Reset zoom |
| `F11` | Full screen | `F12` | DevTools |
| `F9` | Reader mode | `Ctrl+Shift+P` | Command palette |
| `Ctrl+Shift+A` | Command palette (alias) | `Ctrl+Shift+N` | Private tab |
| `Ctrl+Shift+\` | Split view with current tab | `Ctrl+Shift+K` | Keyboard shortcuts |

The command palette is one list over open tabs, history, and 22 shell commands, scored by subsequence match. Commands are weighted above tabs, so `zoom` reaches *Zoom in* before a matching URL, and they only enter the list once you type — an empty palette still opens on tabs and history. Selecting a command runs the same IPC the menu does, so nothing is duplicated between the two surfaces.

## Install

Prebuilt artifacts are attached to the [latest GitHub release](https://github.com/Giggs1909/bravest-browser/releases/latest).

| Platform | Artifact |
| --- | --- |
| Windows x64 | `BravestBrowserStandaloneSetup.exe`, `bravest-v<version>-win32-x64.zip` |
| Windows ARM64 | `BravestBrowserStandaloneSetupArm64.exe`, `bravest-v<version>-win32-arm64.zip` |
| macOS Apple silicon | `Bravest-Browser-arm64.dmg`, `Bravest-Browser-arm64.pkg` |
| macOS Intel | `Bravest-Browser-x64.dmg`, `Bravest-Browser-x64.pkg` |
| macOS universal | `Bravest-Browser-universal.dmg`, `Bravest-Browser-universal.pkg` |
| Linux amd64 | `bravest-browser_<version>_amd64.deb`, `bravest-browser-<version>-1.x86_64.rpm` |
| Linux arm64 | `bravest-browser_<version>_arm64.deb`, `bravest-browser-<version>-1.aarch64.rpm` |
| Android | `BravestMonoarm64.apk`, `Bravestarm64Universal.apk`, `BravestUniversal.aab` |

Every asset ships with a `.sha256` next to it, plus one combined `SHA256SUMS.txt` per release.

Windows also ships `BravestSetup.exe`, a self-contained installer that extracts the release binary to `%LOCALAPPDATA%\Bravest\Application\bravest.exe`, creates Start Menu and Desktop shortcuts, and registers under `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Bravest`; `BravestSetup.exe --uninstall` removes shortcuts and registry entries. It never touches an installed Brave browser.

## Build from source

Rust 1.100.1 was used to cut 0.2.0. Full prerequisites, the CI lane matrix, installer, Android, and iOS builds, and troubleshooting are in [docs/BUILD.md](docs/BUILD.md).

**Windows** (GNU toolchain-qualified command; the stock MSVC toolchain does not carry the GNU target or its prebuilt std):

```powershell
cargo +stable-x86_64-pc-windows-gnu build --release
# -> target\release\bravest.exe
```

**macOS** (Xcode Command Line Tools required):

```bash
cargo build --release
cargo install cargo-bundle
```

**Linux** (Debian/Ubuntu packages):

```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev patchelf
cargo build --release
```

## Architecture

- [`tao`](https://github.com/tauri-apps/tao) owns the native window and event loop; [`wry`](https://github.com/tauri-apps/wry) creates one transparent chrome webview plus one child webview per tab.
- Chrome pages and tab pages speak to Rust over a document-title IPC channel (`'B' + JSON`), with helper scripts injected at document start.
- `CHORDS` (28 global shortcut commands) and `CONFIG` (20 settings commands, accepted only from internal pages) gate what a page is allowed to ask Rust to do.
- Shields builds an `adblock-rust` engine from bundled lists plus user `filters/*.txt`, caches it by content hash, blocks requests through WebView2 on Windows, and injects cosmetic CSS and scriptlets.
- Settings persist as JSON at `%APPDATA%\Bravest\config.json`; theme presets resolve to CSS tokens pushed into every webview.

Full IPC contract, allowlists, tab model, Shields pipeline, and theme token flow: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Roadmap

- Password manager
- Tab groups
- Extensions
- Sync

## Contributing, security, license

- **Contributing** - [CONTRIBUTING.md](CONTRIBUTING.md); build notes in [docs/BUILD.md](docs/BUILD.md); bug and feature forms in [.github/ISSUE_TEMPLATE](.github/ISSUE_TEMPLATE).
- **Ecosystem** - [docs/ECOSYSTEM.md](docs/ECOSYSTEM.md) lists the Rust browsers Bravest was measured against (Brave, Chromium, Servo, Sirocco, Verso, Blitz, Chuzz, wry) and exactly what was borrowed from each.
- **Security** — report vulnerabilities privately via GitHub Security Advisories; see [SECURITY.md](SECURITY.md).
- **License** — Mozilla Public License 2.0 ([LICENSE](LICENSE)); third-party components and bundled filter lists are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Built on [`wry`](https://github.com/tauri-apps/wry), [`tao`](https://github.com/tauri-apps/tao), and [`adblock-rust`](https://github.com/brave/adblock-rust), rendering with WebView2, WKWebView, and WebKitGTK. Bundled filter lists come from Brave, EasyList, EasyPrivacy, and uBlock Origin; details in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
