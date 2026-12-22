plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val keystoreFile: String? = System.getenv("KEYSTORE_FILE")?.takeIf { it.isNotBlank() }
val keystorePassword: String? = System.getenv("KEYSTORE_PASSWORD")?.takeIf { it.isNotBlank() }
val keystoreAlias: String? = System.getenv("KEY_ALIAS")?.takeIf { it.isNotBlank() }
val keystoreKeyPassword: String? = System.getenv("KEY_PASSWORD")?.takeIf { it.isNotBlank() }
val hasReleaseKeystore = keystoreFile != null &&
    keystorePassword != null &&
    keystoreAlias != null &&
    keystoreKeyPassword != null

android {
    namespace = "dev.bravest.browser"
    compileSdk = 36
    buildToolsVersion = "36.0.0"

    defaultConfig {
        applicationId = "dev.bravest.browser"
        minSdk = 26
        targetSdk = 36
        versionCode = System.getenv("BRAVEST_VERSION_CODE")?.toIntOrNull() ?: 1
        versionName = System.getenv("BRAVEST_VERSION")?.takeIf { it.isNotBlank() } ?: "0.1.0"
        vectorDrawables {
            useSupportLibrary = true
        }
    }

    // One APK per ABI plus a fat fallback, so release assets can carry the same
    // per-ABI matrix Brave ships. CI renames the outputs to the Bravest asset names.
    splits {
        abi {
            isEnable = true
            reset()
            include("armeabi-v7a", "arm64-v8a", "x86", "x86_64")
            isUniversalApk = true
        }
    }

    signingConfigs {
        if (hasReleaseKeystore) {
            create("release") {
                storeFile = file(keystoreFile!!)
                storePassword = keystorePassword
                keyAlias = keystoreAlias
                keyPassword = keystoreKeyPassword
            }
        }
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
        }
        release {
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            // No signing secrets in CI -> debug key, so the APK still installs.
            signingConfig = signingConfigs.findByName("release")
                ?: signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        viewBinding = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

dependencies {
    implementation("androidx.appcompat:appcompat:1.8.0")
    implementation("androidx.webkit:webkit:1.18.0")
}
