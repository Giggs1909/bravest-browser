# Building Bravest

Bravest 0.2.0 is built with Rust 1.100.1 (Cargo 1.100.1, edition 2024). The desktop shell is one Cargo package, `bravest`, with two binaries:

- `bravest` (`src/main.rs`) — the browser shell.
- `bravest-setup` (`src/bin/setup.rs`) — the Windows installer, behind the `installer` feature.

Android (`android/`) and iOS (`ios/`) are separate native projects. Full prerequisites, CLI commands, signing, and release steps for those shells live in [android/README.md](../android/README.md) and [ios/README.md](../ios/README.md).

## Platform matrix

| Target | Architecture | CI runner | Release artifact |
| --- | --- | --- | --- |
| Windows | x64 | `windows-latest` | `bravest-<version>-windows-x64.zip` |
| Windows | ARM64 | `windows-11-arm` | `bravest-<version>-windows-arm64.zip` |
| macOS | Apple silicon | `macos-latest` | `bravest-<version>-macos-arm64.dmg` |
| macOS | Intel | `macos-15-intel` | `bravest-<version>-macos-x64.dmg` |
| Linux | amd64 | `ubuntu-24.04` | `bravest-<version>-linux-amd64.deb` |
| Linux | arm64 | `ubuntu-24.04-arm` | `bravest-<version>-linux-arm64.deb` |
| Android | device ABIs built by Gradle | `ubuntu-latest` | `bravest-<version>-android.apk` |
| iOS | device arm64 / simulator | `macos-latest` | `Bravest-simulator.zip`, unsigned archive (CI artifacts) |

## Desktop prerequisites

### Windows

- Rust toolchain `stable-x86_64-pc-windows-gnu` (1.100.1 was used for 0.2.0). The stock MSVC toolchain does not carry the GNU target or its prebuilt std, so use the toolchain-qualified Cargo commands below.

  ```powershell
  rustup toolchain install stable-x86_64-pc-windows-gnu
  ```

- A MinGW-w64 toolchain on `PATH` for linking the GNU target (for example `mingw-w64-x86_64-gcc` from MSYS2). `windres` from the same toolchain embeds the executable icon; without it the build still succeeds with a warning and no icon resource.
- Microsoft Edge WebView2 Runtime, which supplies the browser engine on Windows (preinstalled on Windows 11 and current Windows 10).

### macOS

- Xcode Command Line Tools (`xcode-select --install`), providing the linker, SDK, and WKWebView frameworks.
- Rust 1.100.1 (or the toolchain pinned by the release lane).
- Optional: `cargo install cargo-bundle` if you want to wrap the binary yourself.

### Linux (Debian / Ubuntu)

```bash
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev patchelf
```

`wry` 0.58 links WebKitGTK 4.1 (`webkit2gtk-4.1`) and GTK 3. Plus the Rust toolchain.

## Desktop builds

### Windows

```powershell
cargo +stable-x86_64-pc-windows-gnu build --release
# -> target\release\bravest.exe
```

`build.rs` embeds the application icon and version block on Windows only: when `CARGO_CFG_TARGET_OS` is `windows` it writes `<OUT_DIR>\bravest.rc` holding `1 ICON "bravest.ico"` (resolved through `-I assets`) and a `VERSIONINFO` block built from `CARGO_PKG_VERSION`, then compiles it with `windres` (from `WINDRES`, a sibling of `CC`/`CXX`/`AR`/`LD`/`*_LINKER`, or `PATH`, trying the target-matched `pe-*` format first and refusing objects built for the wrong machine) and passes the object to the binary link with `cargo:rustc-link-arg-bins`. If no candidate produces a matching-architecture object it emits the warning `windres cannot produce a <arch> resource; building without icon resources` and continues.

Release profile settings in `Cargo.toml`: `lto = true`, `codegen-units = 1`, `strip = true`. The release binary uses the Windows GUI subsystem (no console window); debug builds keep the console for logs.

The viewport screenshot command (`src/shot.rs`) is Windows-only and captures the window region below the chrome strip with GDI `PrintWindow`. On macOS and Linux, commands with no native path report `not supported on this platform` through the chrome log and stderr.

### Windows installer (`BravestSetup.exe`)

The installer is the second Cargo binary, `bravest-setup`. It is excluded from default builds by `required-features = ["installer"]` because it embeds the release payload at compile time:

- `src/bin/setup.rs` includes `installer/payload/bravest.exe` with `include_bytes!`.
- `installer/payload/` is gitignored and starts empty, so the release `bravest.exe` must be built and copied there first.
- The wizard UI is `src/setup.html`; the brand mark comes from `assets/bravest-256.png`.

Build steps from the repository root:

```powershell
cargo +stable-x86_64-pc-windows-gnu build --release

New-Item -ItemType Directory -Force installer\payload | Out-Null
Copy-Item target\release\bravest.exe installer\payload\bravest.exe

cargo +stable-x86_64-pc-windows-gnu build --release --features installer --bin bravest-setup
Copy-Item target\release\bravest-setup.exe BravestSetup.exe
```

What the installer does when run:

1. Extracts the embedded payload to `%LOCALAPPDATA%\Bravest\Application\bravest.exe` in 64 KiB chunks with a progress bar.
2. Copies itself into the install directory as `bravest-setup.exe`.
3. Creates shortcuts `Bravest.lnk` in `%APPDATA%\Microsoft\Windows\Start Menu\Programs\` and on the desktop (`%USERPROFILE%\Desktop\`, falling back to `%APPDATA%\Desktop\`), via PowerShell `WScript.Shell`.
4. Registers `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Bravest` with `DisplayName` `Bravest`, `DisplayVersion` `159.1.101.63`, `Publisher` `Bravest`, `DisplayIcon`, `InstallLocation`, `UninstallString` `"<install dir>\bravest-setup.exe" --uninstall`, `EstimatedSize`, `NoModify=1`, and `NoRepair=1`.

`BravestSetup.exe --uninstall` removes the shortcuts and the registry entries. The installer's `VERSION` constant (`159.1.101.63`, used as the Add/Remove Programs version) is separate from the crate version `0.2.0`. The installer never touches an installed Brave browser or its data.

### macOS

```bash
cargo build --release
cargo install cargo-bundle
```

The binary is written to `target/release/bravest`. The crate has no `[package.metadata.bundle]` table in `Cargo.toml`, so `cargo bundle` uses its own defaults; the `bravest-<version>-macos-arm64.dmg` and `bravest-<version>-macos-x64.dmg` artifacts are produced in the release workflow lanes.

On macOS the shell uses WKWebView. `wry` 0.58 exposes no subresource request interception there, so Shields runs only cosmetic hiding, scriptlets, and top-level `blocked_by` navigation checks.

### Linux

```bash
cargo build --release
# -> target/release/bravest
```

The release workflow packages `.deb` artifacts (`bravest-<version>-linux-amd64.deb`, `bravest-<version>-linux-arm64.deb`) on `ubuntu-24.04` and `ubuntu-24.04-arm`. WebKitGTK has the same Shields limitation as macOS: no subresource interception in `wry` 0.58, only cosmetic CSS, scriptlets, and top-level navigation checks.

## Desktop CI lanes

The desktop release workflow (`.github/workflows/release.yml`) runs six lanes and attaches one artifact per lane:

| Runner | Target | Artifact |
| --- | --- | --- |
| `windows-latest` | Windows x64 | `bravest-<version>-windows-x64.zip` |
| `windows-11-arm` | Windows ARM64 | `bravest-<version>-windows-arm64.zip` |
| `macos-latest` | macOS Apple silicon | `bravest-<version>-macos-arm64.dmg` |
| `macos-15-intel` | macOS Intel | `bravest-<version>-macos-x64.dmg` |
| `ubuntu-24.04` | Linux amd64 | `bravest-<version>-linux-amd64.deb` |
| `ubuntu-24.04-arm` | Linux arm64 | `bravest-<version>-linux-arm64.deb` |

`.github/workflows/release.yml` is checked in. It runs on pushes to `master` that touch `src/**`, `Cargo.toml`, `Cargo.lock`, `build.rs`, `assets/**`, or the workflow file, on `v*` tags, and on `workflow_dispatch`, with top-level `permissions: contents: read`. A `version` job resolves the version: a `v*` tag without its `v`, otherwise the `Cargo.toml` version.

Each lane runs `cargo build --release` on its own runner (no `--target`), packages its files under `dist/`, and uploads them as a GitHub Actions artifact plus `SHA256SUMS-<lane>.txt`:

- Windows: `{id}-zip` carries the `.zip` and checksums; `{id}-setup` carries `bravest-<version>-<lane>-setup.exe`. The setup binary is built with `cargo build --release --features installer --bin bravest-setup` after copying the release `bravest.exe` to `installer/payload/bravest.exe`.
- macOS: `{id}` carries the `.dmg`, a `.zip`, and checksums. The `.app` bundle is assembled by hand (`Bravest.app/Contents/{MacOS/bravest,Resources/AppIcon.png,Info.plist}`, bundle id `dev.bravest.browser`, `LSMinimumSystemVersion 11.0`); with `MACOS_CERT_P12` configured it is Developer ID signed (`--options runtime --timestamp`), submitted with `notarytool --wait`, and stapled, otherwise ad-hoc signed (`codesign --sign -`).
- Linux: `{id}` carries the `.deb`, a `.tar.gz`, and checksums. The `.deb` is built by hand with `/usr/bin/bravest`, a hicolor icon, `bravest.desktop` (`Network;WebBrowser;`, `http`/`https` MIME types), `Depends: libwebkit2gtk-4.1-0, libgtk-3-0`, and `postinst`/`postrm` scripts that run `update-desktop-database` and `gtk-update-icon-cache`.

On `v*` tags only, the `release` job (`needs: [version, windows, macos, linux]`, `permissions: contents: write`) downloads all artifacts and publishes them with `softprops/action-gh-release@v2`, generated release notes, an asset table, and signing-status notes: Windows artifacts are unsigned; macOS builds are signed and notarized only when a Developer ID certificate is configured, otherwise ad-hoc. The mobile workflow is checked in and documented below.

## Android build

Requirements ([android/README.md](../android/README.md)):

- JDK 17
- Android SDK Platform 36 (`platforms;android-36`) and Build-Tools 36.0.0 (`build-tools;36.0.0`)
- Gradle 9.9.4. The version and distribution SHA-256 are pinned in `android/gradle/wrapper/gradle-wrapper.properties` (`gradle-9.9.4-bin.zip`), but the wrapper JAR is intentionally not checked in, so invoke the `gradle` command directly instead of `./gradlew`.

Project settings in `android/app/build.gradle.kts`: Android Gradle Plugin `9.5.3`, Kotlin `2.5.0`, namespace/applicationId `dev.bravest.browser` (debug builds add the `.debug` suffix), `compileSdk 36`, `minSdk 26`, `targetSdk 36`, `versionCode 1`, `versionName 0.1.0`, Java 17.

From the `android/` directory:

```bash
cd android
gradle assembleDebug
gradle assembleRelease bundleRelease --no-daemon --stacktrace
```

Or from the repository root:

```bash
gradle --project-dir android assembleRelease bundleRelease --no-daemon --stacktrace
```

Outputs:

- `android/app/build/outputs/apk/release/app-release.apk`
- `android/app/build/outputs/bundle/release/app-release.aab`
- Debug APK: `android/app/build/outputs/apk/debug/app-debug.apk` (`adb install -r android/app/build/outputs/apk/debug/app-debug.apk`)

### Release signing

`app/build.gradle.kts` reads four environment variables:

| Variable | Value |
| --- | --- |
| `KEYSTORE_FILE` | Absolute path to the keystore; a relative path resolves against `android/app` |
| `KEYSTORE_PASSWORD` | Keystore password |
| `KEY_ALIAS` | Key alias |
| `KEY_PASSWORD` | Key password |

When all four are non-blank the release APK/AAB is signed with that key. When any is missing or blank, Gradle falls back to debug signing; the APK still installs with "Unknown sources" enabled, but Google Play rejects it.

Generate a keystore and verify a signed build:

```bash
keytool -genkeypair -v -keystore bravest-release.jks -alias bravest \
  -keyalg RSA -keysize 4096 -validity 10000 \
  -dname "CN=Bravest, OU=Mobile, O=Bravest, L=Unknown, ST=Unknown, C=US"

apksigner verify --print-certs android/app/build/outputs/apk/release/app-release.apk
```

## iOS build

Requirements ([ios/README.md](../ios/README.md)):

- macOS with Xcode 15 or newer (iOS 17 SDK)
- XcodeGen (`brew install xcodegen`)

`ios/project.yml` drives XcodeGen: Swift 5.9, bundle ID `dev.bravest.browser`, deployment target iOS 17.0, `MARKETING_VERSION 0.1.0`, `CURRENT_PROJECT_VERSION 1`, `TARGETED_DEVICE_FAMILY "1,2"`.

Generate the project and build for the simulator:

```bash
cd ios
xcodegen generate

xcodebuild \
  -project Bravest.xcodeproj \
  -scheme Bravest \
  -configuration Debug \
  -sdk iphonesimulator \
  -destination 'generic/platform=iOS Simulator' \
  -derivedDataPath build \
  CODE_SIGNING_ALLOWED=NO \
  build
```

The app lands at `build/Build/Products/Debug-iphonesimulator/Bravest.app`. Zip it for sharing or CI:

```bash
ditto -c -k --sequesterRsrc --keepParent \
  build/Build/Products/Debug-iphonesimulator/Bravest.app \
  Bravest-simulator.zip
```

Install on a booted simulator with `xcrun simctl install booted build/Build/Products/Debug-iphonesimulator/Bravest.app`.

An unsigned device archive is a compile check only:

```bash
xcodebuild archive \
  -project Bravest.xcodeproj \
  -scheme Bravest \
  -configuration Release \
  -sdk iphoneos \
  -archivePath build/Bravest.xcarchive \
  CODE_SIGNING_ALLOWED=NO \
  archive
```

It cannot be installed and cannot be submitted to TestFlight or the App Store. Device and distribution builds require an Apple Developer Program membership (USD $99/year), a registered bundle ID (`dev.bravest.browser` or your own), a Development or Distribution certificate with a provisioning profile, and `DEVELOPMENT_TEAM` set for the target. Export an IPA with `xcodebuild -exportArchive` and an `ExportOptions.plist` (`method` `development`, `ad-hoc`, or `app-store`).

The current asset catalog defines an `AppIcon` slot without an image; add a 1024x1024 PNG at `ios/Bravest/Assets.xcassets/AppIcon.appiconset/AppIcon.png` to clear the asset warning.

## Mobile CI

`.github/workflows/mobile.yml` runs on pushes to `master` that touch `android/**`, `ios/**`, or the workflow file, on `v*` tags, and on `workflow_dispatch`. It has read-only repository permissions by default and a non-cancelling concurrency group (`mobile-${{ github.workflow }}-${{ github.ref }}`).

- **`android` job** (`ubuntu-latest`): Temurin JDK 17, `android-actions/setup-android@v3`, `sdkmanager "build-tools;36.0.0" "platforms;android-36"`, Gradle 9.9.4 via `gradle/actions/setup-gradle@v4`, then `gradle --project-dir android assembleRelease bundleRelease --no-daemon --stacktrace`. The release keystore variables come from repository secrets; when unset the build is debug-signed. The job verifies the APK signature with `"$ANDROID_HOME/build-tools/36.0.0/apksigner" verify --print-certs "$APK"` and uploads artifacts `bravest-android` (files `android/app/build/outputs/apk/release/*.apk` and `android/app/build/outputs/bundle/release/*.aab`, `if-no-files-found: error`).
- **`ios` job** (`macos-latest`): `brew install xcodegen`, `xcodegen generate` in `ios/`, the simulator build with `CODE_SIGNING_ALLOWED=NO`, `ditto` zip, and upload of artifact `bravest-ios-simulator` (`ios/Bravest-simulator.zip`). It also runs the unsigned device archive and records in the step summary that the archive is not installable without Apple signing.
- **`release` job**: runs only for `v*` tags, depends on `[android, ios]`, gets `contents: write` on `ubuntu-latest`, downloads `bravest-android` into `dist/android`, and publishes a GitHub release with `softprops/action-gh-release@v2` attaching `dist/android/**/*.apk`. Its release body notes that the APK is attached (debug-signed fallback when signing secrets are unset; install with Unknown sources), the AAB is only a workflow artifact, the iOS simulator zip is a workflow artifact only, the unsigned archive is a compile check, and a device IPA requires an Apple Developer Program membership plus certificate and provisioning profile.

## Verification

The crate carries unit tests in `src/main.rs`, `src/config.rs`, and `src/shields.rs`:

```bash
cargo test
```

Run it before opening a pull request.

## Troubleshooting

| Symptom | Cause | Fix |
| --- | --- | --- |
| `error: toolchain 'stable-x86_64-pc-windows-gnu' is not installed` | The GNU toolchain was never installed by rustup. | `rustup toolchain install stable-x86_64-pc-windows-gnu` |
| Linker errors (`gcc`/`ld`/`dlltool` not found) on Windows | A MinGW-w64 linker is not on `PATH` for the GNU target. | Install a MinGW-w64 toolchain (e.g. MSYS2 `mingw-w64-x86_64-gcc`) and add its `bin` to `PATH`. |
| `cargo:warning=windres not found; building without icon resources` | `windres` is not on `PATH` and `WINDRES` is unset. | Install the MinGW binutils or set `WINDRES` to the absolute path of `windres.exe`; the build still links without the icon. |
| `couldn't read installer/payload/bravest.exe` (or `include_bytes!` error) when building `bravest-setup` | `installer/payload/` is empty and gitignored. | Build the release `bravest.exe` and copy it to `installer/payload/bravest.exe` first. |
| Linux configure error: `pkg-config` cannot find `webkit2gtk-4.1` (or `gtk+-3.0`) | WebKitGTK 4.1 development files are missing. | Install the apt packages listed under Linux prerequisites and check `pkg-config --modversion webkit2gtk-4.1`. |
| `./gradlew` fails because the wrapper JAR is missing | The wrapper JAR is intentionally not checked in. | Use Gradle 9.9.4 directly: `gradle --project-dir android assembleRelease`. |
| Android release APK is signed with the debug key | One or more of `KEYSTORE_FILE`, `KEYSTORE_PASSWORD`, `KEY_ALIAS`, `KEY_PASSWORD` is missing or blank. | Export all four and rebuild; verify with `apksigner verify --print-certs`. |
| Xcode asset warning about `AppIcon` | `AppIcon.appiconset` has a slot but no image. | Add a 1024x1024 PNG `ios/Bravest/Assets.xcassets/AppIcon.appiconset/AppIcon.png`. |
| iOS build fails signing in CI or locally without a team | No development team or certificate configured. | Build with `CODE_SIGNING_ALLOWED=NO` for simulator/compile checks, or set `DEVELOPMENT_TEAM` plus certificate and profile. |
| Unsigned iOS archive will not install or upload | Unsigned archives are compile checks only. | Enroll in the Apple Developer Program (USD $99/year), sign with a Distribution certificate and provisioning profile, export an IPA. |
