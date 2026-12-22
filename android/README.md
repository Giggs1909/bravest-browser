# Bravest for Android

Multi-tab `WebView` browser with an AMOLED-black UI and a bundled Bravest home page.

## Requirements

- JDK 17
- Android SDK Platform 36 (`platforms;android-36`)
- Android SDK Build-Tools 36.0.0 (`build-tools;36.0.0`)
- Gradle 9.9.4 (the version and SHA-256 are pinned in `gradle/wrapper/gradle-wrapper.properties`; the wrapper JAR is intentionally not checked in)

## Build

From the repository root:

```bash
cd android
gradle assembleDebug
gradle assembleRelease bundleRelease --no-daemon --stacktrace
```

Outputs:

- APK: `android/app/build/outputs/apk/release/app-release.apk`
- AAB: `android/app/build/outputs/bundle/release/app-release.aab`

Install the debug build on a connected device:

```bash
adb install -r android/app/build/outputs/apk/debug/app-debug.apk
```

## Release signing

`app/build.gradle.kts` reads four environment variables:

| Variable | Value |
| --- | --- |
| `KEYSTORE_FILE` | Absolute path to the keystore file (a relative path resolves against `android/app`) |
| `KEYSTORE_PASSWORD` | Keystore password |
| `KEY_ALIAS` | Signing key alias |
| `KEY_PASSWORD` | Key password |

When all four are set and non-blank, `release` is signed with that key. When any is missing or blank, `release` falls back to the `debug` signing config: the APK still installs, but Google Play will not accept it.

Generate a 4096-bit RSA keystore valid for 10,000 days:

```bash
keytool -genkeypair -v -keystore bravest-release.jks -alias bravest -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=Bravest, OU=Mobile, O=Bravest, L=Unknown, ST=Unknown, C=US"
```

Then export the variables:

```bash
export KEYSTORE_FILE="$PWD/bravest-release.jks"
export KEYSTORE_PASSWORD="<keystore password>"
export KEY_ALIAS="bravest"
export KEY_PASSWORD="<key password>"
```

PowerShell equivalent:

```powershell
$env:KEYSTORE_FILE = "<absolute path>\bravest-release.jks"
$env:KEYSTORE_PASSWORD = "<keystore password>"
$env:KEY_ALIAS = "bravest"
$env:KEY_PASSWORD = "<key password>"
```

`keystore.properties.example` lists the same variable names for reference; nothing reads that file automatically. Verify a built APK's signer with:

```bash
apksigner verify --print-certs android/app/build/outputs/apk/release/app-release.apk
```
