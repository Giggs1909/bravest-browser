# Bravest release rules. Shrinking is disabled (isMinifyEnabled = false);
# kept here for future R8 runs: WebView JS interfaces are resolved by name.
-keepclassmembers class * {
    @android.webkit.JavascriptInterface <methods>;
}
