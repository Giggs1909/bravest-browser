# Security Policy

## Supported versions

| Version | Supported |
| --- | --- |
| 0.1.x | Yes |
| Earlier | No (0.1.0 is the first release) |

## Reporting a vulnerability

Report privately through GitHub Security Advisories:

**https://github.com/Giggs1909/bravest/security/advisories/new**

Do not open a public issue for a vulnerability. Include:

- Affected version and platform (Windows x64/ARM64, macOS arm64/x64, Linux amd64/arm64, Android, iOS). On desktop, include the WebView2, macOS, or WebKitGTK version where relevant.
- Steps to reproduce, with a minimal URL, page, config snippet, or sample file.
- Impact: what a remote page or local attacker gains (request-blocking bypass, file read/write, code execution, data exposure, privilege boundary crossed).
- Any proof of concept, kept inside the advisory.

## Scope

In scope:

- The `bravest` desktop binary and the `bravest-setup` installer.
- The Shields integration: `blocked_by`, `decide_request`, WebView2 request filtering, cosmetic CSS, scriptlets, filter-list handling, and the engine cache (`src/shields.rs`).
- IPC between built-in pages and Rust: the `CHORDS` and `CONFIG` allowlists, `internal_page`, and bounds on page-supplied data in `src/main.rs`.
- Config, theme, download, and path handling (`src/config.rs`, `src/main.rs`).
- The Android and iOS shells (`android/`, `ios/`).
- The release workflows and published artifacts.

Out of scope (report upstream):

- Vulnerabilities in `wry`, `tao`, Microsoft Edge WebView2, Apple WKWebView/WebKit, or WebKitGTK that Bravest does not make worse.
- Vulnerabilities in `adblock-rust` or in the bundled third-party filter lists.
- Filter-list false negatives (ads or trackers that still load) and site breakage.
- Features listed in the README roadmap (private mode, per-site Shields panel, password manager, reader mode, tab groups, extensions, sync).
- Findings that require a compromised device, an unlocked browser profile, or attacker-controlled local files.

## After the report

Maintainers review reports in the advisory thread and will confirm scope, ask for reproduction details if needed, and coordinate a fix and advisory disclosure there. Keep the details private until an advisory is published. No bug bounty is offered.
