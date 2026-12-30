cmake_minimum_required(VERSION 3.22.1)
project(scancad_android_jni C)

# Expected prebuilt Rust cdylib produced by scripts/build_android_apk.sh via cargo-ndk
set(SCANCAD_RUST_LIB "${CMAKE_CURRENT_SOURCE_DIR}/../app/src/main/jniLibs/${ANDROID_ABI}/libscancad_android_bridge.so")

add_library(scancad_android_bridge SHARED IMPORTED)
set_target_properties(scancad_android_bridge PROPERTIES IMPORTED_LOCATION "${SCANCAD_RUST_LIB}")

add_library(scancad_android_jni SHARED jni_shim.c)
target_link_libraries(scancad_android_jni scancad_android_bridge log)
