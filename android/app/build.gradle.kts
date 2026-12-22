plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "app.jithub.android"
    compileSdk = 34

    defaultConfig {
        applicationId = "app.jithub.android"
        minSdk = 24
        targetSdk = 34
        versionCode = 5
        versionName = "0.5.0"
    }

    signingConfigs {
        create("release") {
            storeFile = file("../keystore/jithub.jks")
            storePassword = "jithub2026"
            keyAlias = "jithub"
            keyPassword = "jithub2026"
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("release")
        }
        debug {
            isMinifyEnabled = false
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    buildFeatures { buildConfig = false }
    lint {
        checkReleaseBuilds = false
        abortOnError = false
    }
}

dependencies {
    // 仅依赖 Kotlin 标准库 + Android Framework 视图，不使用 AndroidX / Compose / WebView
}
