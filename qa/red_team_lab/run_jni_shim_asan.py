#!/usr/bin/env python3
"""Host-side ASan+UBSan test harness for apps/android/rust-bridge/jni_shim.c.

Uses a minimal stub <jni.h> implementing JVM copy semantics for NewStringUTF so
we can verify bounds checks, 32-bit overflow rejection, oversized URI blocking,
free-after-copy ordering, and pending JVM exception handling under AddressSanitizer
and UndefinedBehaviorSanitizer even when the Android NDK is unavailable.
"""

import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
JNI_SHIM = ROOT / "apps/android/rust-bridge/jni_shim.c"

STUB_JNI_H = r"""
#ifndef _STUB_JNI_H_
#define _STUB_JNI_H_
#include <stdint.h>
#include <stddef.h>
#define JNIEXPORT
#define JNICALL
#define JNI_ABORT 2
typedef int32_t jint;
typedef int32_t jsize;
typedef int8_t jbyte;
typedef uint8_t jboolean;
typedef void* jobject;
typedef void* jbyteArray;
typedef const char* jstring;
typedef struct JNINativeInterface_ JNINativeInterface_;
typedef const JNINativeInterface_* JNIEnv;
struct JNINativeInterface_ {
    jstring (*NewStringUTF)(JNIEnv*, const char*);
    jsize (*GetArrayLength)(JNIEnv*, jbyteArray);
    jbyte* (*GetByteArrayElements)(JNIEnv*, jbyteArray, jboolean*);
    void (*ReleaseByteArrayElements)(JNIEnv*, jbyteArray, jbyte*, jint);
    jsize (*GetStringUTFLength)(JNIEnv*, jstring);
    const char* (*GetStringUTFChars)(JNIEnv*, jstring, jboolean*);
    void (*ReleaseStringUTFChars)(JNIEnv*, jstring, const char*);
    jboolean (*ExceptionCheck)(JNIEnv*);
};
#endif
"""

HARNESS_C = r"""
#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "jni.h"

extern jstring Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeAnalyzeFrame(
    JNIEnv*, jobject, jbyteArray, jint, jint, jbyteArray);
extern jstring Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeParsePairingUri(
    JNIEnv*, jobject, jstring);

static int g_pending_exc = 0;
static int g_bridge_called = 0;
static int g_freed = 0;
static jsize g_arr_len = 0;
static jbyte g_buf[64];

char *scancad_bridge_analyze_frame(const uint8_t *gp, size_t gl, int w, int h, const uint8_t *pp, size_t pl) {
    (void)gp; (void)gl; (void)w; (void)h; (void)pp; (void)pl;
    g_bridge_called++;
    return strdup("{\"ok\":true}");
}
char *scancad_bridge_parse_pairing_uri(const char *u) {
    (void)u;
    g_bridge_called++;
    return strdup("{\"ok\":true}");
}
void scancad_bridge_free_string(char *p) { g_freed++; free(p); }

static jstring m_NewStringUTF(JNIEnv *e, const char *s) { (void)e; return s ? strdup(s) : NULL; }
static jsize m_GetArrayLength(JNIEnv *e, jbyteArray a) { (void)e; (void)a; return g_arr_len; }
static jbyte* m_GetByteArrayElements(JNIEnv *e, jbyteArray a, jboolean *c) { (void)e; (void)a; (void)c; return g_buf; }
static void m_ReleaseByteArrayElements(JNIEnv *e, jbyteArray a, jbyte *b, jint m) { (void)e; (void)a; (void)b; (void)m; }
static jsize m_GetStringUTFLength(JNIEnv *e, jstring s) { (void)e; return (jsize)strlen(s); }
static const char* m_GetStringUTFChars(JNIEnv *e, jstring s, jboolean *c) { (void)e; (void)c; return s; }
static void m_ReleaseStringUTFChars(JNIEnv *e, jstring s, const char *p) { (void)e; (void)s; (void)p; }
static jboolean m_ExceptionCheck(JNIEnv *e) { (void)e; return (jboolean)(g_pending_exc != 0); }

int main(void) {
    JNINativeInterface_ table = {
        m_NewStringUTF, m_GetArrayLength, m_GetByteArrayElements, m_ReleaseByteArrayElements,
        m_GetStringUTFLength, m_GetStringUTFChars, m_ReleaseStringUTFChars, m_ExceptionCheck
    };
    JNIEnv env = &table;
    jstring r;

    /* 1. Null array rejected */
    r = Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeAnalyzeFrame(&env, NULL, NULL, 4, 4, NULL);
    assert(r && strstr(r, "error") != NULL); free((void*)r);

    /* 2. 32-bit multiplication overflow rejected (50000 * 50000) */
    g_arr_len = 16;
    r = Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeAnalyzeFrame(&env, NULL, g_buf, 50000, 50000, NULL);
    assert(r && strstr(r, "error") != NULL); free((void*)r);

    /* 3. Oversized frame buffer (>48 MiB) rejected */
    g_arr_len = 49 * 1024 * 1024;
    r = Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeAnalyzeFrame(&env, NULL, g_buf, 1, 1, NULL);
    assert(r && strstr(r, "error") != NULL); free((void*)r);

    /* 4. Valid small frame passes through, JVM gets independent copy, Rust string freed */
    g_arr_len = 16;
    r = Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeAnalyzeFrame(&env, NULL, g_buf, 4, 4, NULL);
    assert(r && strcmp(r, "{\"ok\":true}") == 0); free((void*)r);
    assert(g_bridge_called == 1 && g_freed == 1);

    /* 5. Pending JVM exception on analyze returns NULL and still frees Rust string */
    g_pending_exc = 1;
    r = Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeAnalyzeFrame(&env, NULL, g_buf, 4, 4, NULL);
    assert(r == NULL && g_freed == 2);
    g_pending_exc = 0;

    /* 6. Oversized pairing URI (>2048 B) rejected before calling Rust bridge */
    char big[2200]; memset(big, 'a', sizeof(big) - 1); big[sizeof(big) - 1] = '\0';
    int before = g_bridge_called;
    r = Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeParsePairingUri(&env, NULL, big);
    assert(r && strstr(r, "2048") != NULL); free((void*)r);
    assert(g_bridge_called == before);

    /* 7. Null URI rejected */
    r = Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeParsePairingUri(&env, NULL, NULL);
    assert(r && strstr(r, "Null") != NULL); free((void*)r);

    /* 8. Pending JVM exception on URI returns NULL before calling Rust bridge */
    g_pending_exc = 1;
    r = Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeParsePairingUri(&env, NULL, "scancad-pair://v1?ok=1");
    assert(r == NULL && g_bridge_called == before);
    g_pending_exc = 0;

    /* 9. Valid URI passes through and frees Rust string */
    r = Java_com_nexvora_scancad_capture_rust_ScanCadNative_nativeParsePairingUri(&env, NULL, "scancad-pair://v1?ok=1");
    assert(r && strcmp(r, "{\"ok\":true}") == 0); free((void*)r);
    assert(g_bridge_called == before + 1 && g_freed == 3);

    printf("JNI_SHIM_ASAN_PASS: 9/9 assertions passed (-Wall -Wextra -Werror -fsanitize=address,undefined)\n");
    return 0;
}
"""


def main() -> None:
    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        (d / "jni.h").write_text(STUB_JNI_H, encoding="utf-8")
        (d / "harness.c").write_text(HARNESS_C, encoding="utf-8")
        exe = d / "test_jni"
        cmd = [
            "gcc", "-std=c11", "-Wall", "-Wextra", "-Werror",
            "-fsanitize=address,undefined", "-fno-omit-frame-pointer",
            f"-I{td}", str(JNI_SHIM), str(d / "harness.c"), "-o", str(exe),
        ]
        comp = subprocess.run(cmd, capture_output=True, text=True)
        if comp.returncode != 0:
            raise SystemExit(f"Compile failed:\n{comp.stderr}")
        run = subprocess.run([str(exe)], capture_output=True, text=True)
        if run.returncode != 0:
            raise SystemExit(f"ASan/UBSan run failed:\n{run.stdout}\n{run.stderr}")
        print(run.stdout.strip())


if __name__ == "__main__":
    main()
