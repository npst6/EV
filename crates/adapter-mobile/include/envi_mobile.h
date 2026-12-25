// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

/* envi_mobile.h - Panic-safe C-ABI header for iOS Keyboard Extension & Android JNI. */
#ifndef ENVI_MOBILE_H
#define ENVI_MOBILE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct EnViMobileHandle EnViMobileHandle;

typedef enum EnViMobileActionKind {
    ENVI_MOBILE_NO_OP = 0,
    ENVI_MOBILE_PASS_THROUGH = 1,
    ENVI_MOBILE_SET_COMPOSING_TEXT = 2,
    ENVI_MOBILE_COMMIT_TEXT = 3,
    ENVI_MOBILE_IOS_PROXY_DELTA = 4,
    ENVI_MOBILE_FINISH_COMPOSING = 5,
} EnViMobileActionKind;

typedef struct EnViMobileResult {
    EnViMobileActionKind kind;
    char *text_utf8;
    size_t delete_backward_count;
    uint64_t focus_epoch;
    uint64_t seq;
} EnViMobileResult;

EnViMobileHandle *envi_mobile_new(uint8_t platform, uint8_t method, uint8_t modern_tone);
void envi_mobile_free(EnViMobileHandle *handle);
void envi_mobile_free_string(char *ptr_str);
uint64_t envi_mobile_field_changed(EnViMobileHandle *handle, uint8_t is_password_field);
EnViMobileResult envi_mobile_on_tap(
    EnViMobileHandle *handle,
    uint8_t key_kind,
    uint32_t unicode_scalar,
    uint64_t timestamp_ms
);

#ifdef __cplusplus
}
#endif

#endif /* ENVI_MOBILE_H */
