# Changelog

All notable changes to Bravest are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions use [Semantic Versioning](https://semver.org/).

## [0.2.0] - 2026-12-23

### Added

- **New brand mark** - a black rounded-square tile with a lime outline and a geometric `B` replaces the old lion assets. `assets/make_brand.py` regenerates `bravest-256.png`, `bravest.b64`, `bravest.rgba`, and `bravest.ico`; the window icon, chrome, installer, and release workflow all read the new files.
- **Bang shortcuts** - the omnibox resolves `!g` / `!google`, `!ddg`, `!b`, `!gh`, `!yt`, `!w` / `!wiki`, `!r`, `!so`, `!npm`, `!crates`, `!maps`, and `!image` / `!images`; a bare bang opens that site's home page and an unknown bang falls through to normal search.
- **Keyboard shortcuts overlay** - `Ctrl+Shift+K`, the app menu, or `Keyboard shortcuts` in the command palette opens a panel listing 30 shortcuts across tabs, navigation, and pages.
- **Zoom pill** - the toolbar gains a zoom pill that shows the active tab's zoom (via the new `zoom` field in the state push), highlights when it differs from 100%, and resets zoom when clicked.
- **Live New Tab** - the start page shows a live clock, greeting, and date above the search pill, and the site tiles are editable in place; tile changes persist through a queued `set_ntp_sites` IPC message.

### Changed

- **UI overhaul** - chrome, New Tab, Settings, History, Bookmarks, Downloads, and Setup share one lime-on-black design system: pill omnibox, large icons, hairline borders, 12-16 px radii, lime focus rings, and 120-160 ms transitions that respect reduced-motion. Settings is grouped into eight cards.
- **Window background** - the window and webviews are created with the configured theme background, so resizing no longer flashes a mismatched colour.
- **Release profile** - `opt-level = "s"` trims the release binary from 9,169,408 bytes to 8,502,784 bytes.
- **Tests** - `bravest-core` covers the bang resolver; core suite at 39 tests and desktop at 9 tests.

## [0.1.2] - 2026-12-23

### Added

- **Private tabs** - `Ctrl+Shift+N`, the app menu, or the command palette opens a tab that never touches history, the saved session, the per-host zoom table, or the reopen-closed stack. The New Tab grid shows default quick links only, the tab is styled with a grey inset bar, grayscale favicon and italic title, and closing it adds nothing to `Ctrl+Shift+T`.
- **Per-site Shields panel** - clicking the lion opens a small panel under it showing the site host, the number of requests blocked on that site, and a single toggle that flips Shields for that host. `Escape` or a click outside closes it, and every other overlay closes this one when it opens.
- **Split View** - `Ctrl+Shift+\` or the tab context menu shows a second tab beside the active one, each owning half the content area. The active tab keeps the left pane and keyboard focus, the partner tab is marked with an accent underline, and closing, selecting, or opening a tab clears a stale split.

## [0.1.1] - 2026-12-22

### Added

- **Command palette** - `Ctrl+Shift+P` (alias `Ctrl+Shift+A`) opens one list over open tabs, history, and 19 shell commands, scored by a subsequence match. Commands are weighted above tabs so typing `zoom` reaches `Zoom in` before a matching URL. Commands only enter the list once you type, so the empty palette still opens on tabs and history.
- **Shared core crate** - `crates/bravest-core` carries config, Shields, and the filter lists as `rlib` + `cdylib` + `staticlib`, with a C ABI (`bravest_version`, `bravest_default_config_json`, `bravest_theme_tokens_json`, `bravest_free_string`) so the Android and iOS shells can reuse the same config and blocking engine.
- **Responsive chrome** - the toolbar now degrades in a fixed order instead of collapsing: menus cap at the viewport at 1000 px, tabs shrink to 170 px at 860 px, Home drops at 720 px, inactive tabs go icon-only and the star hides at 620 px, and the nav buttons tighten to 26 px at 460 px. The address bar never loses width and the window buttons never move.
- **Responsive pages** - New Tab drops to a two-column tile grid under 480 px; Settings, History, Downloads, and Bookmarks trim their side padding under 520 px.
- **HTTPS-Only mode** - a Settings toggle rewrites every plain-`http` navigation to `https` before the page loads. Loopback, RFC 1918 ranges, link-local, `.local` and `.onion` hosts are exempt because no certificate can exist for them; the exemption is host-based, so `user:pw@host:port` forms are handled too.
- **Reader mode** - `F9`, the menu, or the command palette rebuilds the current page as one centred black article. Extraction scores candidate containers by text length minus twice the link text, drops navigation and boilerplate, and keeps the original `<body>` node alive so toggling back restores the page without a reload.
- **Pinned tabs survive a restart** - pinning is written to `config.json` immediately and re-applied at startup; a pin whose tab is gone is dropped on the next save.

### Changed

- **Engine identity** - every `msEdge*` WebView2 feature is now disabled, `Edg/` is stripped from the user agent, and `navigator.userAgentData` is overridden to report `Bravest`, so no site sees an Edge build.
- **Startup and memory** - browser flags now include `--process-per-site`, `--renderer-process-limit=4`, `--disable-background-networking`, `--disable-component-update`, `--disable-domain-reliability`, `--disable-sync`, `--disable-breakpad`, `--no-first-run`, `--no-default-browser-check`, and a 128 MiB disk cache.
- **State pushes** - the shell drops a chrome-state push when the serialized payload is identical to the last one, so idle tabs stop re-rendering the strip.
- **Release profile** - `panic = "abort"` alongside `lto` and `strip` for a smaller binary.

### Fixed

- Release builds now link with a complete GNU binutils set, which also restores `windres` and embeds the application icon.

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
