plugins { id("com.android.application"); id("org.jetbrains.kotlin.android") }
android {
    namespace = "com.aivideo.forge"; compileSdk = 36
    defaultConfig { applicationId = "com.aivideo.forge"; minSdk = 24; targetSdk = 36; versionCode = 1; versionName = "1.3.1" }
    signingConfigs { create("release") { storeFile = file("../keystore/macang.jks"); storePassword = "macang2026"; keyAlias = "macang"; keyPassword = "macang2026" } }
    buildTypes { release { isMinifyEnabled = false; signingConfig = signingConfigs.getByName("release") }; debug { isMinifyEnabled = false } }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    kotlinOptions { jvmTarget = "17" }; buildFeatures { buildConfig = false }; lint { checkReleaseBuilds = false; abortOnError = false }
}
dependencies {}
