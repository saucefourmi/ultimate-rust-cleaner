# Conserver JNA et les bindings UniFFI générés
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class uniffi.cleaner_android_ffi.** { *; }
-dontwarn java.awt.**
