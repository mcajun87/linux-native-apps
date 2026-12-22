plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.macang.client"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.macang.client"
        minSdk = 24
        targetSdk = 36
        versionCode = 75
        versionName = "5.30.1"
    }

    signingConfigs {
        create("release") {
            storeFile = file("../keystore/macang.jks")
            storePassword = "macang2026"
            keyAlias = "macang"
            keyPassword = "macang2026"
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("release")
        }
        debug { isMinifyEnabled = false }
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
    // 仅 Kotlin 标准库 + Android Framework 视图/HTTP/JSON，不使用 AndroidX / Compose / WebView
}
