plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "agency.oneorigin.intouch"
    compileSdk = 36

    defaultConfig {
        applicationId = "agency.oneorigin.intouch"
        minSdk = 26
        targetSdk = 36
        versionCode = 3
        versionName = "0.3.0"

        ndk {
            // Both 64-bit and 32-bit ARM, so the CI-built APK installs on any
            // Android 8+ phone. A local build on an ARM64 host can pass
            // -PintouchArm64Only when the 32-bit JNI library is unavailable;
            // the APK then advertises only arm64-v8a instead of shipping a
            // half-populated 32-bit slice.
            abiFilters += if (project.hasProperty("intouchArm64Only")) {
                listOf("arm64-v8a")
            } else {
                listOf("arm64-v8a", "armeabi-v7a")
            }
        }
    }

    signingConfigs {
        // Distribution key, supplied out-of-band so no secret lives in the repo.
        // See docs/DISTRIBUTION.md for the keystore escrow procedure.
        create("release") {
            val store = System.getenv("INTOUCH_KEYSTORE")
            if (store != null) {
                storeFile = file(store)
                storePassword = System.getenv("INTOUCH_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("INTOUCH_KEY_ALIAS")
                keyPassword = System.getenv("INTOUCH_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
            versionNameSuffix = "-debug"
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            // A configured distribution key wins; an unconfigured checkout still
            // produces an installable (debug-signed) build for local testing.
            signingConfig = if (System.getenv("INTOUCH_KEYSTORE") != null) {
                signingConfigs.getByName("release")
            } else {
                signingConfigs.getByName("debug")
            }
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

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }

    androidResources {
        generateLocaleConfig = false
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.05.00"))
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.biometric:biometric:1.1.0")
    implementation("androidx.fragment:fragment-ktx:1.8.9")
    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.9.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.9.0")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    debugImplementation("androidx.compose.ui:ui-tooling")
}
