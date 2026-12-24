// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

/* vietime_mac.h - Panic-safe C-ABI header for macOS IMKInputController integration. */
#ifndef VIETIME_MAC_H
#define VIETIME_MAC_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct VietImeMacHandle VietImeMacHandle;

typedef enum VietImeMacActionKind {
    VIETIME_MAC_PASS_THROUGH = 0,
    VIETIME_MAC_HANDLED_NO_OP = 1,
    VIETIME_MAC_SET_MARKED_TEXT = 2,
    VIETIME_MAC_INSERT_TEXT = 3,
    VIETIME_MAC_UNMARK_TEXT = 4,
    VIETIME_MAC_YIELD_TO_APP = 5,
} VietImeMacActionKind;

typedef struct VietImeMacResult {
    VietImeMacActionKind kind;
    char *text_utf8;
    size_t backspaces;
    size_t cursor_chars;
    uint64_t focus_epoch;
    uint64_t seq;
} VietImeMacResult;

VietImeMacHandle *vietime_mac_new(uint8_t method, uint8_t modern_tone);
void vietime_mac_free(VietImeMacHandle *handle);
void vietime_mac_set_legacy_mode(VietImeMacHandle *handle, uint8_t enabled);
void vietime_mac_set_smart_restore(VietImeMacHandle *handle, uint8_t enabled);
char *vietime_mac_convert_charset(const char *text_utf8, uint8_t mode);
void vietime_mac_set_config(VietImeMacHandle *handle, uint8_t method, uint8_t modern_tone);
void vietime_mac_free_string(char *ptr_str);

uint64_t vietime_mac_focus_changed(
    VietImeMacHandle *handle,
    const char *bundle_id_utf8,
    const char *client_class_utf8
);

VietImeMacResult vietime_mac_handle_key(
    VietImeMacHandle *handle,
    uint16_t key_code,
    uint64_t modifier_flags,
    uint32_t unicode_scalar,
    uint64_t timestamp_ms,
    uint32_t rtt_ms,
    uint8_t is_synthetic
);

VietImeMacResult vietime_mac_report_conflict(
    VietImeMacHandle *handle,
    uint8_t conflict_code
);

char *vietime_mac_export_diagnostics_json(VietImeMacHandle *handle);
char *vietime_mac_take_typing_report(VietImeMacHandle *handle);
void vietime_mac_set_auto_capitalize(VietImeMacHandle *handle, uint8_t enabled);
void vietime_mac_set_quick_typing(VietImeMacHandle *handle, uint8_t enabled);
void vietime_mac_set_macros_only(VietImeMacHandle *handle, uint8_t enabled);

uint8_t vietime_mac_add_macro(
    VietImeMacHandle *handle,
    const char *trigger_utf8,
    const char *replacement_utf8
);

void vietime_mac_clear_macros(VietImeMacHandle *handle);

void vietime_mac_set_remote_policy(
    VietImeMacHandle *handle,
    uint8_t policy
);

void vietime_mac_set_auto_correct(
    VietImeMacHandle *handle,
    uint8_t enabled
);

void vietime_mac_set_w_standalone_u_horn(
    VietImeMacHandle *handle,
    uint8_t enabled
);

uint8_t vietime_mac_verify_update(
    const char *tag_utf8,
    const uint8_t *sums,
    size_t sums_len,
    const uint8_t *sig,
    size_t sig_len,
    const char *asset_utf8,
    const char *sha_hex_utf8
);

#ifdef __cplusplus
}
#endif

#endif /* VIETIME_MAC_H */
