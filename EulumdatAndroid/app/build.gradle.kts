import java.util.Base64
import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// Load .env file from app directory
val envFile = file(".env")
val envProperties = Properties().apply {
    if (envFile.exists()) {
        envFile.inputStream().use { load(it) }
    }
}

fun getEnvProperty(key: String, default: String = ""): String {
    return envProperties.getProperty(key) ?: System.getenv(key) ?: default
}

android {
    namespace = "eu.trahe.eulumdat"
    compileSdk = 36

    // Name output files as "eulumdat-release.aab" instead of "app-release.aab"
    base.archivesName.set("eulumdat")

    defaultConfig {
        applicationId = getEnvProperty("APPLICATION_ID", "eu.trahe.eulumdat")
        minSdk = 26
        targetSdk = 36
        versionCode = getEnvProperty("VERSION_CODE", "1").toIntOrNull() ?: 1
        versionName = getEnvProperty("VERSION_NAME", "2.0.0")

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        vectorDrawables {
            useSupportLibrary = true
        }

        // Enable NDK for native libraries
        ndk {
            // phones and tablets, the emulator (scripts/build-android.sh builds these two)
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    // Signing configuration - supports local file OR base64 (for CI)
    signingConfigs {
        create("release") {
            // Option 1: Local keystore file (for local development)
            val localKeystore = file("eulumdat.keystore")

            // Option 2: Base64 encoded keystore from .env (for CI/CD)
            val keystoreBase64 = getEnvProperty("ANDROID_KEYSTORE_BASE64")

            when {
                localKeystore.exists() -> {
                    // Use local keystore file
                    storeFile = localKeystore
                    storePassword = getEnvProperty("KEYSTORE_PASSWORD")
                    keyAlias = getEnvProperty("KEY_ALIAS", "eulumdat")
                    keyPassword = getEnvProperty("KEY_PASSWORD")
                }
                keystoreBase64.isNotEmpty() -> {
                    // Decode base64 keystore to temp file (CI/CD)
                    val keystoreFile = File.createTempFile("keystore", ".jks", buildDir)
                    keystoreFile.writeBytes(Base64.getDecoder().decode(keystoreBase64))
                    storeFile = keystoreFile
                    storePassword = getEnvProperty("KEYSTORE_PASSWORD")
                    keyAlias = getEnvProperty("KEY_ALIAS", "eulumdat")
                    keyPassword = getEnvProperty("KEY_PASSWORD")
                }
            }
        }
    }

    // Two copies of one app: `play` sells Candelabra Pro through Google Play
    // Billing; `direct` (an APK from outside the store) shows what is Pro and
    // cannot sell it, so it carries no billing code.
    flavorDimensions += "store"
    productFlavors {
        create("play") { dimension = "store" }
        create("direct") { dimension = "store" }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            // Use release signing if configured
            val releaseConfig = signingConfigs.findByName("release")
            if (releaseConfig?.storeFile != null) {
                signingConfig = releaseConfig
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }

    kotlinOptions {
        jvmTarget = "1.8"
    }

    buildFeatures {
        compose = true
    }

    composeOptions {
        kotlinCompilerExtensionVersion = "1.5.4"
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
        // The native library compressed in the APK and unpacked at install:
        // AGP 8.2 aligns stored libraries to 4 KB in the zip, which devices
        // with 16 KB pages refuse (AGP 8.5.1+ aligns them to 16 KB).
        jniLibs {
            useLegacyPackaging = true
        }
    }
}

dependencies {
    // Core Android
    implementation("androidx.core:core-ktx:1.12.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.6.2")
    implementation("androidx.activity:activity-compose:1.8.1")

    // Compose
    implementation(platform("androidx.compose:compose-bom:2023.10.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")

    // JNA and coroutines for the uniffi bindings (the bridge's async calls)
    // (5.17+: its JNI library is aligned for devices with 16 KB pages)
    implementation("net.java.dev.jna:jna:5.17.0@aar")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.7.3")

    // Google Play Billing: the Play build's shop for Candelabra Pro
    "playImplementation"("com.android.billingclient:billing:8.0.0")
    // (the billing library brings an old androidx.fragment; the file dialogs'
    // activity results need 1.3 or newer: release lint stops the build otherwise)
    "playImplementation"("androidx.fragment:fragment:1.6.2")

    // Testing
    testImplementation("junit:junit:4.13.2")
    // (Android's org.json is a stub in JVM tests)
    testImplementation("org.json:json:20231013")
    androidTestImplementation("androidx.test.ext:junit:1.1.5")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.5.1")
    androidTestImplementation(platform("androidx.compose:compose-bom:2023.10.01"))
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
    debugImplementation("androidx.compose.ui:ui-tooling")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}
