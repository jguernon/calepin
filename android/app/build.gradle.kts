// Calepin Android: Compose UI, SQLite store, code-based P2P sync (same wire format as src/sync.rs).
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// The version comes from Cargo.toml, like the desktop's.
val versionCalepin: String = rootProject.file("../Cargo.toml").readLines()
    .first { it.startsWith("version = ") }
    .substringAfter('"').substringBefore('"')

android {
    namespace = "ca.calepin"
    compileSdk = 37

    defaultConfig {
        applicationId = "ca.calepin"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = versionCalepin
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

    buildFeatures {
        compose = true
        buildConfig = true
    }
}

dependencies {
    // Same versions as Jasette (its Gradle cache is reused read-only).
    implementation(platform("androidx.compose:compose-bom:2026.09.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-core:1.7.8")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.core:core-ktx:1.19.1")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    // The blur behind the bars and the drawer (Haze) and the liquid glass + button (haze-glass).
    implementation("dev.chrisbanes.haze:haze:2.1.0")
    implementation("dev.chrisbanes.haze:haze-blur:2.1.0")
    implementation("dev.chrisbanes.haze:haze-glass:2.1.0")
    // JVM unit tests: real org.json (the one in android.jar is only a stub off-device).
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20250517")
}
