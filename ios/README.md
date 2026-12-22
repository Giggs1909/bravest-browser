# Bravest for iOS

SwiftUI + `WKWebView` browser for iOS 17+, with an AMOLED-black UI and a native home screen. The Xcode project is generated from `project.yml` by XcodeGen.

## Requirements

- macOS with Xcode 15 or newer (iOS 17 SDK)
- XcodeGen (`brew install xcodegen`)

## Generate and build

```bash
cd ios
xcodegen generate
```

Build for the simulator:

```bash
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

The app is written to `build/Build/Products/Debug-iphonesimulator/Bravest.app`.

Zip it for sharing or CI:

```bash
ditto -c -k --sequesterRsrc --keepParent \
  build/Build/Products/Debug-iphonesimulator/Bravest.app \
  Bravest-simulator.zip
```

Install on a booted Simulator with `xcrun simctl install booted build/Build/Products/Debug-iphonesimulator/Bravest.app`.

Build an unsigned archive (compile check only):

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

An unsigned archive cannot be installed on a physical device and is not accepted by TestFlight or the App Store.

## Signing for devices and distribution

A device-installable or distributable IPA requires:

- Apple Developer Program membership, USD $99/year (individual or organization; organization enrollment also needs a D-U-N-S number)
- The `dev.bravest.browser` bundle ID registered in the developer portal, or automatic signing with a development team
- An Apple Development certificate for local devices, or an Apple Distribution certificate plus a matching provisioning profile for ad-hoc/App Store builds
- `DEVELOPMENT_TEAM` set in `project.yml`, or passed on the `xcodebuild` command line via `DEVELOPMENT_TEAM=<TEAM_ID>`
- Export through `xcodebuild -exportArchive` with an `ExportOptions.plist` (`method` set to `development`, `ad-hoc`, or `app-store`)

Add a 1024×1024 PNG named `AppIcon.png` (referenced in `Contents.json`) to `Bravest/Assets.xcassets/AppIcon.appiconset/` before archiving for distribution. The catalog currently defines the icon slot without an image, so expect an asset warning until it is added.
