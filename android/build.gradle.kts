plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.hypothesi.device_ai_apis"
    compileSdk = 36

    defaultConfig {
        minSdk = 21

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        consumerProguardFiles("consumer-rules.pro")
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    kotlinOptions {
        jvmTarget = "1.8"
    }
}

dependencies {

    implementation("androidx.core:core-ktx:1.17.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("com.google.android.material:material:1.13.0")

    // ML Kit dependencies for Vision APIs.
    //
    // Latin OCR is always bundled. Other script models are compileOnly — host
    // apps opt in by declaring the dependency in their own build.gradle.kts.
    // This keeps the plugin lightweight while allowing full script coverage.
    // See README for the opt-in instructions.
    implementation("com.google.mlkit:text-recognition:16.0.0")
    compileOnly("com.google.mlkit:text-recognition-japanese:16.0.1")
    compileOnly("com.google.mlkit:text-recognition-chinese:16.0.0")
    compileOnly("com.google.mlkit:text-recognition-korean:16.0.0")
    compileOnly("com.google.mlkit:text-recognition-devanagari:16.0.0")
    implementation("com.google.mlkit:barcode-scanning:17.2.0")
    implementation("com.google.mlkit:face-detection:16.1.6")
    implementation("com.google.mlkit:image-labeling:17.0.8")
    implementation("com.google.mlkit:language-id:17.0.5")

    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.7.0")
    implementation(project(":tauri-android"))
}
