# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

# If your project uses WebView with JS, uncomment the following
# and specify the fully qualified class name to the JavaScript interface
# class:
#-keepclassmembers class fqcn.of.javascript.interface.for.webview {
#   public *;
#}

# Uncomment this to preserve the line number information for
# debugging stack traces.
#-keepattributes SourceFile,LineNumberTable

# If you keep the line number information, uncomment this to
# hide the original source file name.
#-renamesourcefileattribute SourceFile

# ML Kit (QR tarayıcı): bileşen kayıtçıları yansımayla yüklenir; R8 kurucularını silerse
# tarayıcı başlamaz ve uygulama çöker (G5 B1).
-keep class * implements com.google.firebase.components.ComponentRegistrar { <init>(); }
-keep class com.google.mlkit.** { *; }
-keep class com.google.android.gms.internal.mlkit_vision_barcode.** { *; }
-dontwarn com.google.mlkit.**
# M3 (B1 doğrulaması): ML Kit'in ortak/vision iç paketleri ve Firebase bileşen keşfi de yansımayla çalışır;
# barkod eklentisinin komut ve argüman sınıfları Tauri'ce yansımayla çağrılır.
-keep class com.google.android.gms.internal.mlkit_vision_common.** { *; }
-keep class com.google.android.gms.internal.mlkit_common.** { *; }
-keep class com.google.firebase.components.** { *; }
-keep class app.tauri.barcodescanner.** { *; }
-dontwarn com.google.android.gms.internal.mlkit_**
