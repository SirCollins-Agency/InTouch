# Keep the JNI bridge and its Kotlin entry point.
-keep class agency.oneorigin.intouch.NativeCore { *; }
-keepclasseswithmembernames class * {
    native <methods>;
}
