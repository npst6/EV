/* SPDX-License-Identifier: MIT OR Apache-2.0 */
/* Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com> */
/* Cầu nối JNI chuẩn giữa `EnViInputMethodService.kt` và `libadapter_mobile.so` (`envi_mobile.h`). */

#include <jni.h>
#include <stdint.h>
#include <stdlib.h>

#include "../../../crates/adapter-mobile/include/envi_mobile.h"

JNIEXPORT jlong JNICALL
Java_io_github_npst6_ev_EnViNativeBridge_nativeNew(
    JNIEnv *env,
    jobject thiz,
    jint platform,
    jint method,
    jint modern_tone
) {
    (void)env;
    (void)thiz;
    EnViMobileHandle *handle = envi_mobile_new(
        (uint8_t)platform,
        (uint8_t)method,
        (uint8_t)modern_tone
    );
    return (jlong)(uintptr_t)handle;
}

JNIEXPORT void JNICALL
Java_io_github_npst6_ev_EnViNativeBridge_nativeFree(
    JNIEnv *env,
    jobject thiz,
    jlong handle_ptr
) {
    (void)env;
    (void)thiz;
    if (handle_ptr != 0) {
        envi_mobile_free((EnViMobileHandle *)(uintptr_t)handle_ptr);
    }
}

JNIEXPORT jlong JNICALL
Java_io_github_npst6_ev_EnViNativeBridge_nativeFieldChanged(
    JNIEnv *env,
    jobject thiz,
    jlong handle_ptr,
    jboolean is_password
) {
    (void)env;
    (void)thiz;
    if (handle_ptr == 0) {
        return 0;
    }
    return (jlong)envi_mobile_field_changed(
        (EnViMobileHandle *)(uintptr_t)handle_ptr,
        is_password ? 1u : 0u
    );
}

JNIEXPORT jobject JNICALL
Java_io_github_npst6_ev_EnViNativeBridge_nativeOnTap(
    JNIEnv *env,
    jobject thiz,
    jlong handle_ptr,
    jint key_kind,
    jint unicode_scalar,
    jlong timestamp_ms
) {
    (void)thiz;
    jclass cls = (*env)->FindClass(env, "io/github/npst6/ev/TapAction");
    if (cls == NULL) {
        return NULL;
    }
    jmethodID ctor = (*env)->GetMethodID(env, cls, "<init>", "(ILjava/lang/String;)V");
    if (ctor == NULL) {
        return NULL;
    }
    if (handle_ptr == 0) {
        return (*env)->NewObject(env, cls, ctor, (jint)ENVI_MOBILE_PASS_THROUGH, NULL);
    }

    EnViMobileResult res = envi_mobile_on_tap(
        (EnViMobileHandle *)(uintptr_t)handle_ptr,
        (uint8_t)key_kind,
        (uint32_t)unicode_scalar,
        (uint64_t)timestamp_ms
    );

    jstring jtext = NULL;
    if (res.text_utf8 != NULL) {
        jtext = (*env)->NewStringUTF(env, res.text_utf8);
        envi_mobile_free_string(res.text_utf8);
    }
    return (*env)->NewObject(env, cls, ctor, (jint)res.kind, jtext);
}
