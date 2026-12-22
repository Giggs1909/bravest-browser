# Third-party notices

Bravest itself is distributed under the Mozilla Public License 2.0 ([LICENSE](LICENSE)). This file lists the third-party components, embedded filter lists, scriptlet resources, and platform runtimes that Bravest uses or ships, with where each lives in the repository, its upstream license, and the upstream project.

## Summary

| Component | Where it lives | Upstream license | Upstream |
| --- | --- | --- | --- |
| Brave filter lists | `src/lists/brave-*.txt` | MPL-2.0 | https://github.com/brave/adblock-lists |
| EasyList | `src/lists/easylist.txt` | GPL-3.0-or-later and CC-BY-SA-3.0-or-later | https://easylist.to/ |
| EasyPrivacy | `src/lists/easyprivacy.txt` | GPL-3.0-or-later and CC-BY-SA-3.0-or-later | https://easylist.to/ |
| uBlock Origin filters | `src/lists/ublock-filters.txt` | GPL-3.0 | https://github.com/uBlockOrigin/uAssets |
| Bravest built-in filter list | `src/filters.txt` | MPL-2.0 | https://github.com/Giggs1909/bravest |
| Bravest scriptlet resources | `src/resources.json` | MPL-2.0 (project file) | https://github.com/Giggs1909/bravest |
| `adblock` (adblock-rust) | Cargo dependency | MPL-2.0 | https://github.com/brave/adblock-rust |
| `wry` | Cargo dependency | Apache-2.0 OR MIT | https://github.com/tauri-apps/wry |
| `tao` | Cargo dependency | Apache-2.0 | https://github.com/tauri-apps/tao |
| `base64`, `serde`, `serde_json`, `url`, `windows` | Cargo dependencies | MIT OR Apache-2.0 | crates.io (see table below) |
| `webview2-com` | Cargo dependency (Windows) | MIT | https://github.com/wravery/webview2-rs |
| Microsoft Edge WebView2 Runtime | Windows system runtime | Microsoft proprietary / redistributable | https://developer.microsoft.com/microsoft-edge/webview2/ |
| WKWebView / WebKit | macOS and iOS system framework | Apple SDK terms | https://developer.apple.com/documentation/webkit |
| WebKitGTK | Linux system library | LGPL-2.1-or-later | https://webkitgtk.org/ |
| AndroidX AppCompat, AndroidX WebKit | Android Gradle dependencies | Apache-2.0 | https://developer.android.com/jetpack/androidx |

## Filter lists

The bundled lists are embedded at compile time by `src/shields.rs` (`include_str!`) and compiled into one `adblock-rust` engine in this fixed order: `brave-firstparty`, `brave-firstparty-regional`, `brave-firstparty-cname`, `brave-specific`, `brave-cookie-specific`, `brave-unbreak`, `easylist`, `easyprivacy`, `ublock-filters`, then `src/filters.txt`. User lists from `%APPDATA%\Bravest\filters\*.txt` are appended after all bundled lists.

### Brave filter lists

- **What it is:** Brave's regional, first-party, CNAME, cookie-snippet, specific, and unbreak ad-blocking rules in Adblock Plus syntax.
- **Where it lives:** `src/lists/brave-firstparty.txt`, `brave-firstparty-regional.txt`, `brave-firstparty-cname.txt`, `brave-specific.txt`, `brave-cookie-specific.txt`, `brave-unbreak.txt`.
- **Upstream license:** MPL-2.0.
- **Upstream URL:** https://github.com/brave/adblock-lists

### EasyList

- **What it is:** The EasyList ad-blocking filter list (`easylist.txt`, EasyList version noted in the file header).
- **Where it lives:** `src/lists/easylist.txt`.
- **Upstream license:** dual-licensed GPL-3.0-or-later and CC-BY-SA-3.0-or-later.
- **Attribution:** The EasyList authors (https://easylist.to/)
- **Upstream URL:** https://easylist.to/ — https://github.com/easylist/easylist

### EasyPrivacy

- **What it is:** The EasyPrivacy tracking-protection filter list (`easyprivacy.txt`, EasyPrivacy version noted in the file header).
- **Where it lives:** `src/lists/easyprivacy.txt`.
- **Upstream license:** dual-licensed GPL-3.0-or-later and CC-BY-SA-3.0-or-later.
- **Attribution:** The EasyList authors (https://easylist.to/)
- **Upstream URL:** https://easylist.to/ — https://github.com/easylist/easylist

### uBlock Origin filters

- **What it is:** uBlock Origin's general filter list (`ublock-filters.txt`; header names Title uBlock filters and links the uAssets license).
- **Where it lives:** `src/lists/ublock-filters.txt`.
- **Upstream license:** GPL-3.0; upstream license file https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE
- **Upstream URL:** https://github.com/uBlockOrigin/uAssets

### Bravest built-in filter list

- **What it is:** First-party curated list in EasyList/ABP syntax — network rules (`||host^`, `|prefix`, `*`, `@@` exceptions) and cosmetic rules (`##selector`, `host##selector`). Its header notes that cosmetic selectors are joined into one stylesheet rule, so every selector must be valid standard CSS.
- **Where it lives:** `src/filters.txt`, embedded by `src/shields.rs` as the last bundled list.
- **License:** MPL-2.0, as part of the Bravest repository.
- **Upstream URL:** https://github.com/Giggs1909/bravest

### Bravest scriptlet resources

- **What it is:** Embedded scriptlet and redirect resource table consumed through `Engine::use_resources` to power `$redirect` rules and `##+js(...)` scriptlet injections. It contains ten entries: `set-constant.js`, `abort-on-property-read.js`, `abort-on-property-write.js`, `remove-attr.js`, `remove-class.js`, `noeval.js`, `noopjs` (alias `noop.js`), `noop.txt`, `noop.css`, and `1x1.gif`.
- **Where it lives:** `src/resources.json`, embedded by `src/shields.rs` at engine finish time.
- **License:** MPL-2.0, as part of the Bravest repository. Scriptlet names and behavior follow uBlock Origin/uAssets conventions; uAssets is GPL-3.0 (https://github.com/uBlockOrigin/uAssets).
- **Upstream URL:** https://github.com/Giggs1909/bravest

## Rust crates

Direct dependencies from `Cargo.toml`; exact resolved versions are pinned in `Cargo.lock`, and transitive dependencies carry their own licenses from crates.io.

| Crate | Version | Features / target | License | Upstream |
| --- | --- | --- | --- | --- |
| `adblock` (adblock-rust) | 0.13.10 | `css-validation` | MPL-2.0 | https://github.com/brave/adblock-rust |
| `base64` | 0.23.1 | — | MIT OR Apache-2.0 | https://github.com/marshallpierce/rust-base64 |
| `serde` | 1.0.230 | `derive` | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_json` | 1.0.157 | — | MIT OR Apache-2.0 | https://github.com/serde-rs/json |
| `tao` | 0.38.0 | — | Apache-2.0 | https://github.com/tauri-apps/tao |
| `url` | 2.5.9 | — | MIT OR Apache-2.0 | https://github.com/servo/rust-url |
| `wry` | 0.58.2 | `devtools` | Apache-2.0 OR MIT | https://github.com/tauri-apps/wry |
| `webview2-com` | 0.39.1 | Windows only | MIT | https://github.com/wravery/webview2-rs |
| `windows` | 0.62.2 | Windows only; `Win32_Foundation`, `Win32_Security`, `Win32_System_Com`, `Win32_System_Threading`, `Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging` | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |

`adblock` is the crate name of Brave's adblock-rust engine. `wry` and `tao` are the Tauri project's webview and windowing layers.

## Platform runtimes and system libraries

### Microsoft Edge WebView2 Runtime

- **What it is:** The Chromium-based webview runtime used by the Windows desktop build to render the chrome strip and every tab, and the target of the Windows-only network-filter hook (`WebResourceRequested`).
- **Where it is used:** Windows desktop target, via `wry` and `webview2-com`.
- **License:** Proprietary Microsoft software governed by the Microsoft Edge WebView2 Runtime license terms; distributed by Microsoft as a redistributable/Evergreen runtime.
- **Upstream URL:** https://developer.microsoft.com/microsoft-edge/webview2/

### WKWebView / WebKit

- **What it is:** The system webview framework used by the macOS desktop build and the iOS app.
- **Where it is used:** macOS desktop target and `ios/Bravest` via `wry` and `WKWebView`.
- **License:** Apple system framework governed by the Apple SDK license terms; not redistributed by Bravest.
- **Upstream URL:** https://developer.apple.com/documentation/webkit

### WebKitGTK

- **What it is:** The GTK webview library used by the Linux desktop build (`web_kitgtk` backend in `wry`).
- **Where it is used:** Linux desktop target; build-time packages `libwebkit2gtk-4.1-dev` (see [docs/BUILD.md](docs/BUILD.md)).
- **License:** LGPL-2.1-or-later; linked dynamically as a system library.
- **Upstream URL:** https://webkitgtk.org/

## Android libraries

The Android shell (`android/`) depends on the following libraries, resolved by Gradle at build time:

| Library | Version | License | Upstream |
| --- | --- | --- | --- |
| `androidx.appcompat:appcompat` | 1.8.0 | Apache-2.0 | https://developer.android.com/jetpack/androidx/releases/appcompat |
| `androidx.webkit:webkit` | 1.18.0 | Apache-2.0 | https://developer.android.com/jetpack/androidx/releases/webkit |

The Android app renders with the device's Android System WebView (`android.webkit.WebView`); the iOS app renders with the system `WKWebView`.
