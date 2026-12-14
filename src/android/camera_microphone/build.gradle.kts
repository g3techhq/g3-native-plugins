import org.gradle.api.tasks.bundling.AbstractArchiveTask

plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "dev.dioxus.g3_native_plugins.camera_microphone"
    compileSdk = 34

    defaultConfig {
        minSdk = 24
        targetSdk = 34
        consumerProguardFiles("consumer-rules.pro")
    }

    buildTypes {
        getByName("release") {
            isMinifyEnabled = false
        }
        getByName("debug") {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }
}

tasks.withType<AbstractArchiveTask>().configureEach {
    archiveBaseName.set("dx-native-camera-microphone-plugin")
}

dependencies {
    // ComponentActivity's result registry, the one way a library hears the
    // answer to a permission request without owning the Activity. Everything
    // else (permission checks, the Settings intent, the rationale flag) is
    // framework API from 23, and wry already owns the WebView side of this.
    //
    // compileOnly because the host activity already brings androidx.activity
    // with it, the same as the deep-links module.
    compileOnly("androidx.activity:activity-ktx:1.9.0")
}
