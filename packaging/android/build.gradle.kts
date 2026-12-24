plugins {
    id("com.android.application") version "8.7.0"
    id("org.jetbrains.kotlin.android") version "2.0.21"
}

android {
    namespace = "io.github.npst6.ev"
    compileSdk = 35

    defaultConfig {
        applicationId = "io.github.npst6.ev"
        minSdk = 26
        targetSdk = 35
        versionCode = 12
        versionName = "1.0.11"
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
        }
    }
}
