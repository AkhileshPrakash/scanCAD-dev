#include <jni.h>
#include <stdint.h>
#include <stdlib.h>

extern char *scancad_bridge_analyze_frame(
    const uint8_t *gray_ptr,
    size_t gray_len,
    int width,
    int height,
    const uint8_t *prev_ptr,
    size_t prev_len);

extern char *scancad_bridge_parse_pairing_uri(const char *uri_ptr);
extern void scancad_bridge_free_string(char *ptr);

#define MAX_BRIDGE_FRAME_BYTES (48u * 1024u * 1024u)
#define MAX_PAIRING_URI_BYTES 2048

JNIEXPORT jstring JNICALL
Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeAnalyzeFrame(
    JNIEnv *env,
    jobject thiz,
    jbyteArray grayArray,
    jint width,
    jint height,
    jbyteArray prevArray) {
    (void)thiz;
    if (grayArray == NULL || width <= 0 || height <= 0) {
        return (*env)->NewStringUTF(env, "{\"error\":\"Invalid input buffer or dimensions\"}");
    }
    jsize grayLen = (*env)->GetArrayLength(env, grayArray);
    if (grayLen <= 0 || (size_t)grayLen > MAX_BRIDGE_FRAME_BYTES) {
        return (*env)->NewStringUTF(env, "{\"error\":\"Empty or oversized frame buffer\"}");
    }
    if ((uint64_t)width * (uint64_t)height > (uint64_t)grayLen ||
        (uint64_t)width * (uint64_t)height > MAX_BRIDGE_FRAME_BYTES) {
        return (*env)->NewStringUTF(env, "{\"error\":\"Frame dimensions exceed buffer length or safety cap\"}");
    }
    jbyte *grayBytes = (*env)->GetByteArrayElements(env, grayArray, NULL);
    if (grayBytes == NULL) {
        return (*env)->NewStringUTF(env, "{\"error\":\"Failed pinning frame bytes\"}");
    }

    jbyte *prevBytes = NULL;
    jsize prevLen = 0;
    if (prevArray != NULL) {
        prevLen = (*env)->GetArrayLength(env, prevArray);
        if (prevLen >= grayLen && (size_t)prevLen <= MAX_BRIDGE_FRAME_BYTES) {
            prevBytes = (*env)->GetByteArrayElements(env, prevArray, NULL);
        }
    }

    char *json = scancad_bridge_analyze_frame(
        (const uint8_t *)grayBytes,
        (size_t)grayLen,
        (int)width,
        (int)height,
        prevBytes != NULL ? (const uint8_t *)prevBytes : NULL,
        prevBytes != NULL ? (size_t)prevLen : 0);

    if (prevBytes != NULL) {
        (*env)->ReleaseByteArrayElements(env, prevArray, prevBytes, JNI_ABORT);
    }
    (*env)->ReleaseByteArrayElements(env, grayArray, grayBytes, JNI_ABORT);

    if ((*env)->ExceptionCheck(env)) {
        if (json != NULL) {
            scancad_bridge_free_string(json);
        }
        return NULL;
    }
    jstring result = (*env)->NewStringUTF(env, json != NULL ? json : "{\"error\":\"null bridge return\"}");
    if (json != NULL) {
        scancad_bridge_free_string(json);
    }
    return result;
}

JNIEXPORT jstring JNICALL
Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeParsePairingUri(
    JNIEnv *env,
    jobject thiz,
    jstring uri) {
    (void)thiz;
    if (uri == NULL) {
        return (*env)->NewStringUTF(env, "{\"error\":\"Null pairing URI\"}");
    }
    jsize uriUtfBytes = (*env)->GetStringUTFLength(env, uri);
    if ((*env)->ExceptionCheck(env)) {
        return NULL;
    }
    if (uriUtfBytes <= 0 || uriUtfBytes > MAX_PAIRING_URI_BYTES) {
        return (*env)->NewStringUTF(env, "{\"error\":\"Pairing URI empty or exceeds 2048-byte limit\"}");
    }
    const char *cUri = (*env)->GetStringUTFChars(env, uri, NULL);
    if (cUri == NULL) {
        return (*env)->ExceptionCheck(env)
            ? NULL
            : (*env)->NewStringUTF(env, "{\"error\":\"Failed reading pairing URI\"}");
    }
    char *json = scancad_bridge_parse_pairing_uri(cUri);
    (*env)->ReleaseStringUTFChars(env, uri, cUri);

    if ((*env)->ExceptionCheck(env)) {
        if (json != NULL) {
            scancad_bridge_free_string(json);
        }
        return NULL;
    }
    jstring result = (*env)->NewStringUTF(env, json != NULL ? json : "{\"error\":\"null bridge return\"}");
    if (json != NULL) {
        scancad_bridge_free_string(json);
    }
    return result;
}
