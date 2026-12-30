# Keep JNI bridge methods intact under R8 shrinking
-keepclasseswithmembernames class com.nexvora.scancad.capture.rust.ScanCadNative {
    native <methods>;
}
