import org.gradle.api.tasks.bundling.AbstractArchiveTask

plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "dev.dioxus.g3_native_plugins.geolocation"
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
    archiveBaseName.set("dx-native-geolocation-plugin")
}

dependencies {
    // ComponentActivity's result registry, the one way a library hears the
    // answer to a permission request. compileOnly: the host activity already
    // brings androidx.activity. Nothing else: LocationManager is framework
    // API, and the fused provider would force play-services-location on
    // every consumer of this crate.
    compileOnly("androidx.activity:activity-ktx:1.9.0")
}
