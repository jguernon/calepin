// Same AGP and Kotlin Compose plugin as Jasette (already in its Gradle cache).
plugins {
    id("com.android.application") version "9.5.1" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21" apply false
}

// Every build output goes to ../.cache/android-build (never android/**/build).
allprojects {
    layout.buildDirectory.set(rootProject.file("../.cache/android-build/${project.name}"))
}
