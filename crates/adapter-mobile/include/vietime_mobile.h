// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

/* vietime_mobile.h - Panic-safe C-ABI header for iOS Keyboard Extension & Android JNI. */
#ifndef VIETIME_MOBILE_H
#define VIETIME_MOBILE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct VietImeMobileHandle VietImeMobileHandle;

typedef enum VietImeMobileActionKind {
    VIETIME_MOBILE_NO_OP = 0,
    VIETIME_MOBILE_PASS_THROUGH = 1,
    VIETIME_MOBILE_SET_COMPOSING_TEXT = 2,
    VIETIME_MOBILE_COMMIT_TEXT = 3,
    VIETIME_MOBILE_IOS_PROXY_DELTA = 4,
    VIETIME_MOBILE_FINISH_COMPOSING = 5,
} VietImeMobileActionKind;

typedef struct VietImeMobileResult {
    VietImeMobileActionKind kind;
    char *text_utf8;
    size_t delete_backward_count;
    uint64_t focus_epoch;
    uint64_t seq;
} VietImeMobileResult;

VietImeMobileHandle *vietime_mobile_new(uint8_t platform, uint8_t method, uint8_t modern_tone);
void vietime_mobile_free(VietImeMobileHandle *handle);
void vietime_mobile_free_string(char *ptr_str);
uint64_t vietime_mobile_field_changed(VietImeMobileHandle *handle, uint8_t is_password_field);
VietImeMobileResult vietime_mobile_on_tap(
    VietImeMobileHandle *handle,
    uint8_t key_kind,
    uint32_t unicode_scalar,
    uint64_t timestamp_ms
);

#ifdef __cplusplus
}
#endif

#endif /* VIETIME_MOBILE_H */
