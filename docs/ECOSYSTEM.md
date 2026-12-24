# The Rust browser ecosystem, and what Bravest takes from it

Bravest is not a from-scratch engine. It is a browser shell, and every serious
Rust browser is also a shell around somebody else's engine. This page records
which projects were read, what was adopted, and what was deliberately left out,
so the next contributor does not re-litigate the same decisions.

## Projects read

| Project | Engine | Language | What Bravest takes |
| --- | --- | --- | --- |
| [Brave](https://github.com/brave/brave-browser) | Chromium | C++ / TS | The model: Chromium underneath, brand and Shields on top. `adblock-rust` with Brave's own first-party lists, EasyList, EasyPrivacy and uBlock filters; the Shields on/off-per-site semantics; the release asset matrix; MPL-2.0. |
| [Chromium](https://www.chromium.org/chromium-projects/) | Blink / V8 | C++ | The engine both Brave and WebView2 ship, and the upstream of the one Brave hasn't rewritten: the Chromium projects tree (Chromium browser + ChromiumOS). Bravest does not vendor it; it reaches it through WebView2 on Windows, matching Brave's own "Chromium underneath" positioning. |
| [wry](https://github.com/tauri-apps/wry) / [tao](https://github.com/tauri-apps/tao) | WebView2, WKWebView, WebKitGTK | Rust | The host: one native window, one transparent chrome webview, one child webview per tab, native devtools. This is the whole desktop spine. |
| [Servo](https://servo.org/) | Servo | Rust | Reference for where a pure-Rust engine is in 2026 (0.9.0, embeddable WebView API, Speedometer 3.1 at 11.84, average memory down to ~1.0 GB). Not embeddable at Brave parity yet, so it is not a backend. Its embedder API is the escape hatch if WebView2 ever stops being acceptable. |
| [Sirocco](https://github.com/Sm0r3s-source/sirocco) | Servo | Rust | The closest peer in spirit: sidebar tabs, sleeping tabs, a memory-saver mode, an ad blocker, themes. Sleeping tabs and the memory saver are the next two performance items on the roadmap. |
| [Verso](https://github.com/versotile-org/verso) | Servo | Rust | Proof that drawing browser chrome in HTML is the right shape - Bravest's `chrome.html` is the same idea, two years earlier in the product cycle. The project is no longer maintained, so nothing is linked against it. |
| [Chuzz](https://github.com/pathscale/chuzz) | Blitz | Rust | Crate layout: `apps/`, `crates/`, `docs/`, `packaging/`, `tests/`. Bravest splits the same way (`src/`, `android/`, `ios/`, `installer/`, `docs/`). |
| [Blitz](https://github.com/DioxusLabs/blitz) | Stylo | Rust | A modular HTML/CSS renderer for app UIs, not a web browser backend. Watched, not embedded. |
| [rumb](https://rumb.net/en) | Servo + GPUI | Rust | Per-tab webview, shell owns sessions and request filtering. Same architecture Bravest already uses; confirms the split. |
| [qutebrowser](https://github.com/qutebrowser/qutebrowser) / [Min](https://github.com/minbrowser/min) / [Zen](https://zen-browser.app/) | Chromium / Gecko | Python / JS / C++ | Feature vocabulary only: keyboard chords, tab search, compact chrome, vertical tabs, tab groups. Chords, tab search, the shortcuts overlay, and omnibox bangs are shipped; vertical tabs and tab groups are queued. |

## What was deliberately not adopted

- **A Servo backend.** Site compatibility is not there yet (Discord and GitHub still break), and Bravest's promise is Brave parity, not engine research.
- **Electron.** Same engine, 120 MB of runtime, and no native menu or window control. `wry` gives the same webview with a 9 MB binary.
- **CEF.** It would remove WebView2 from Windows, but it ships a second Chromium that has to be patched and distributed per platform - the exact maintenance burden this project avoids by using the OS webview.

## Why this is not an orphan repo

- Six desktop CI lanes (Windows x64/ARM64, macOS arm64/x64/universal, Linux amd64/arm64) plus Android, all building native artifacts on every tag.
- Release, pre-release and debug channels, each publishing real installers, portable zips, symbol zips, checksums.
- `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, issue and PR templates, `dependabot.yml`, and a CI job that runs `fmt`, `clippy` and the test suite.
- MPL-2.0, the same licence as Brave and Servo, with third-party attribution in `THIRD_PARTY_NOTICES.md`.
