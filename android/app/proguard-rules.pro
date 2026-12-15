# Strip verbose debug logging in release builds
-assumenosideeffects class android.util.Log {
    public static int v(...);
    public static int d(...);
    public static int i(...);
}

# Keep Tink & Android Keystore crypto classes intact
-keep class com.google.crypto.tink.** { *; }
-dontwarn com.google.crypto.tink.**
