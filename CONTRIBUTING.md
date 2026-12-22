# Contributing

Bravest is a Rust desktop browser shell (`tao` + `wry` + `adblock-rust`) with separate native Android and iOS shells. Contributions against `master` are welcome through pull requests.

## Setup

Prerequisites and platform packages are in [docs/BUILD.md](docs/BUILD.md). The short version:

- **Windows:** GNU toolchain-qualified Rust (`cargo +stable-x86_64-pc-windows-gnu build --release`); the stock MSVC toolchain does not carry the GNU target or its prebuilt std. `windres` on `PATH` is optional and only embeds the icon.
- **macOS:** Xcode Command Line Tools; `cargo build --release`.
- **Linux (Debian/Ubuntu):** `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libxdo-dev`, `libssl-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`; `cargo build --release`.
- **Android / iOS:** see [android/README.md](android/README.md) and [ios/README.md](ios/README.md).

## Before you open a pull request

1. `cargo test` passes (34 unit tests in `src/main.rs`, `src/config.rs`, `src/shields.rs`, and `src/shot.rs`).
2. Manual smoke test on a platform you touched: launch the build, open a tab, toggle Shields, open Settings, and check a theme.
3. Docs updated when behaviour changes: [README.md](README.md), [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/BUILD.md](docs/BUILD.md).
4. CI workflow changes: both files in `.github/workflows/` must parse as YAML.

No secrets, tokens, keystores, or local build output in commits. `.gitignore` covers `/target`, built executables, `installer/payload/`, and WebView2 output; keep it that way.

## What goes where

| Change | File |
| --- | --- |
| Window, tabs, IPC, themes, built-in pages | `src/main.rs`, `src/*.html` |
| Shields engine, filter lists, scriptlets | `src/shields.rs`, `src/lists/`, `src/filters.txt`, `src/resources.json` |
| Settings, persistence, theme tokens | `src/config.rs` |
| Windows installer | `src/bin/setup.rs`, `src/setup.html` |
| Screenshot encoder | `src/shot.rs` |
| Filter-list and dependency licensing | `THIRD_PARTY_NOTICES.md` |
| CI | `.github/workflows/release.yml`, `.github/workflows/mobile.yml` |

Bundled lists in `src/lists/` are upstream files; do not edit them. Put project-specific rules in `src/filters.txt` (compiled last so its exceptions win), and record any list or dependency you add in `THIRD_PARTY_NOTICES.md`.

## Commits and pull requests

- Use [Conventional Commits](https://www.conventionalcommits.org/): `feat:`, `fix:`, `docs:`, `ci:`, `refactor:`, `test:`, `chore:`. Imperative subject, scope optional (`fix(shields): ...`).
- One logical change per commit; keep every commit buildable.
- Fill in `.github/pull_request_template.md`: what changed, how it was tested, and platform coverage (Windows / macOS / Linux / Android / iOS).
- Link the issue a pull request closes when one exists.

## Code conventions

- Match the surrounding code: naming, error handling, comment density. Comments explain why, not what.
- Built-in pages are compiled in with `include_str!` and themed through `__THEME_TOKENS__`; keep them self-contained, with no external assets.
- Treat page-supplied IPC as untrusted: new page messages go through the `CHORDS` / `CONFIG` allowlists and need a bound on any count, token, or string they carry.
- New filter behavior or scriptlet handling needs a unit test in `src/shields.rs`; new config fields need a round-trip or default test in `src/config.rs`.
- Keep the release matrix native-only: every lane runs on a runner of its own architecture, with no `--target` flags and no cross-compiling.

## Reporting

- Bugs and feature requests: [the issue forms](https://github.com/Giggs1909/bravest/issues/new/choose).
- Security vulnerabilities: do not open a public issue; follow [SECURITY.md](SECURITY.md).

## License

Bravest is MPL-2.0 ([LICENSE](LICENSE)). By contributing you agree your contributions are licensed under the same terms.
