plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "app.zodyvel.zkeystore"
    compileSdk = 36

    defaultConfig {
        minSdk = 30
        consumerProguardFiles("consumer-rules.pro")
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    kotlinOptions {
        jvmTarget = "1.8"
    }
    testOptions {
        unitTests {
            // Robolectric: R.drawable.ic_zv_notif ve manifest kaynakları birim testlerinde de gerekir.
            isIncludeAndroidResources = true
        }
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.9.0")
    implementation("androidx.appcompat:appcompat:1.6.0")
    implementation("androidx.biometric:biometric:1.1.0")
    implementation(project(":tauri-android"))

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.14.1")
    testImplementation("androidx.test:core:1.6.1")
}

// Windows'ta proje yolunda ASCII dışı karakter ("Masaüstü") Gradle test işçisinin sınıf yolu dosyasını bozar
// (ClassNotFoundException). Birim testleri için çıktı klasörü ASCII bir yola alınabilir:
//   gradlew :tauri-plugin-zkeystore:testDebugUnitTest -Pzv.pluginBuildDir=C:/Users/<kullanıcı>/AppData/Local/Zodyvel/build/plugin-keystore
// Verilmezse varsayılan build klasörü kullanılır.
(findProperty("zv.pluginBuildDir") as String?)?.let { layout.buildDirectory.set(file(it)) }

// Türkçe yerelde ("windows".lowercase() -> "wındows") Robolectric'in conscrypt yerel kitaplığı yüklenemez; testler İngilizce yerelde koşar.
tasks.withType<Test>().configureEach {
    systemProperty("user.language", "en")
    systemProperty("user.country", "US")
}
