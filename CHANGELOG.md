# Changelog

All notable changes to Bravest are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions use [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-21

First public release. Built with Rust 1.100.1; crate version `0.1.0`.

### Added

- **Desktop shell** - one native `tao` window hosting a transparent chrome webview and one child `wry` webview per tab, rendering with WebView2 (Windows), WKWebView (macOS), and WebKitGTK (Linux).
- **Tabs** - pinned tabs, tab search, drag to reorder, history (cap 200), session restore, closed-tab reopen (cap 25), bookmarks bar, and new-tab tiles (explicit or the six most recent hosts).
- **Navigation** - omnibox autocomplete, back/forward/home/reload, find in page, default and per-site zoom, DevTools, print, and F11 fullscreen.
- **Themes** - six presets (`amoled` default, `graphite`, `midnight`, `nord`, `light`, `custom`), custom accent and custom three-colour themes, with a white-accent contrast swap.
- **Settings** - hand-editable `%APPDATA%\Bravest\config.json`; search engines `brave`, `google`, `duckduckgo`, `bing`, or a custom `{q}` URL template.
- **Built-in pages** - New Tab, History, Bookmarks, Downloads, Settings, and a first-run Welcome page, compiled into the binary.
- **Shields** - `adblock-rust` 0.13.10 engine over bundled Brave lists, EasyList, EasyPrivacy, uBlock Origin filters, and `src/filters.txt`, plus user lists in `%APPDATA%\Bravest\filters\*.txt`; serialized engine cache (`shields-cache.bin`) keyed by crate version and list content; per-host on/off toggles persisted in config.
- **Blocking** - top-level navigation checks on all desktop platforms; network request blocking, `$removeparam` rewrites, and redirect resources through WebView2 on Windows; cosmetic CSS hiding and `##+js` scriptlets on all three desktop backends.
- **Screenshot (Windows)** - captures the viewport below the chrome strip to `Pictures\Bravest` through GDI `PrintWindow` and a built-in PNG encoder.
- **Windows installer** - `BravestSetup.exe` (`bravest-setup`, `installer` feature) embeds the release binary, extracts it to `%LOCALAPPDATA%\Bravest\Application\bravest.exe`, copies itself as `bravest-setup.exe`, creates Start Menu and Desktop shortcuts, and registers an uninstall entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Bravest`; `--uninstall` reverses it.
- **Windows branding** - requests carry a Bravest user agent (`Chrome/<major>.0.0.0 Safari/537.36 Bravest/0.1.0`, no `Edg/`; major read from the installed WebView2 runtime, fallback 159), the `BROWSER_FLAGS` browser flags, and a `window.bravest = { version }` page signal.
- **Android shell** - Kotlin `WebView` app (`dev.bravest.browser`, `minSdk 26`, `targetSdk 36`), multi-tab, downloads through `DownloadManager`, AMOLED home screen, release signing through `KEYSTORE_*` environment variables.
- **iOS shell** - SwiftUI `WKWebView` app (`dev.bravest.browser`, iOS 17.0), single web view with an AMOLED home screen; XcodeGen project.
- **CI** - `release.yml` native six-lane matrix (Windows x64/ARM64, macOS arm64/x64, Linux amd64/arm64) producing zip, installer, dmg, deb, tar.gz, and per-lane `SHA256SUMS-<lane>.txt`, publishing on `v*` tags; `mobile.yml` builds the Android APK/AAB and an iOS simulator zip plus an unsigned compile check.
- **Docs and tests** - `README.md`, `docs/ARCHITECTURE.md`, `docs/BUILD.md`, `CONTRIBUTING.md`, `SECURITY.md`, `THIRD_PARTY_NOTICES.md`, issue forms, and 34 unit tests across `src/main.rs`, `src/config.rs`, `src/shields.rs`, and `src/shot.rs`.

### Known limitations

- Subresource network blocking and `$removeparam` rewrites run only on Windows (WebView2); macOS and Linux get top-level checks, cosmetic hiding, and scriptlets. The per-site Shields toggle on macOS and Linux switches only those layers.
- Android and iOS do not include the Shields engine; iOS has no tabs in 0.1.0.
- Windows artifacts (`BravestSetup.exe`, `Bravest.exe`) are unsigned; macOS builds are ad-hoc signed unless a Developer ID certificate is configured for signing and notarization.
- `navigator.userAgentData` still reports Microsoft Edge and the renderer is `msedgewebview2.exe`; pages should use the `window.bravest` signal.
- Screenshot is Windows-only; other desktop platforms log `not supported on this platform`.
- Linux `.deb` packages depend on `libwebkit2gtk-4.1-0` and `libgtk-3-0`.
- Not yet present: private mode, per-site Shields panel, password manager, reader mode, tab groups, extensions, sync.
