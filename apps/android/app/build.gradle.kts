plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "com.mcw.launcher"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.mcw.launcher"
        minSdk = 24
        // shortcut: targetSdk 35 satisfies Android 14-17 install checks while keeping legacy packaging for in-process JVM loading
        targetSdk = 35
        versionCode = (project.findProperty("mcwVersionCode") as String?)?.toIntOrNull()?.coerceAtLeast(2) ?: 2
        versionName = "1.5.0-alpha.2"

        ndk {
            abiFilters += listOf("arm64-v8a")
        }

        externalNativeBuild {
            cmake {
                arguments("-DANDROID_STL=c++_shared")
            }
        }
    }

    signingConfigs {
        getByName("debug") {
            val fixedDebug = file("debug.keystore")
            if (fixedDebug.isFile) {
                storeFile = fixedDebug
                storePassword = "android"
                keyAlias = "androiddebugkey"
                keyPassword = "android"
            }
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = true
        }
    }

    externalNativeBuild {
        cmake {
            path = file("src/main/cpp/CMakeLists.txt")
        }
    }

    buildFeatures {
        compose = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }
}

val copyLwjglBridgeJar = tasks.register<Copy>("copyLwjglBridgeJar") {
    dependsOn(":lwjgl-bridge:jar")
    from(project(":lwjgl-bridge").layout.buildDirectory.file("libs/mcw-lwjgl-glfw.jar"))
    into(layout.projectDirectory.dir("src/main/assets/runtime"))
}

tasks.named("preBuild") {
    dependsOn(copyLwjglBridgeJar)
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}
