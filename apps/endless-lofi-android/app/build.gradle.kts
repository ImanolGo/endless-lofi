// The Android app: a thin Kotlin shell around the shared screen (the web
// build, in a WebView) and the native engine (libendless_lofi_android.so).
// Build it with `cargo xtask android`, which first puts both in place.
plugins {
    id("com.android.application")
}

android {
    namespace = "io.github.imanolgo.endlesslofi"
    // Media3 needs 36 to compile against; the app still targets 35.
    compileSdk = 36

    defaultConfig {
        applicationId = "io.github.imanolgo.endlesslofi"
        // AAudio, which the engine plays through, needs Android 8.
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    // Serves the screen's files from the APK at an https address.
    implementation("androidx.webkit:webkit:1.18.0")
    // The media session: notification, lock screen, headset and Bluetooth.
    implementation("androidx.media3:media3-session:1.11.1")
}
