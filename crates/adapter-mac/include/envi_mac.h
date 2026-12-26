// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

/* envi_mac.h - Panic-safe C-ABI header for macOS IMKInputController integration. */
#ifndef ENVI_MAC_H
#define ENVI_MAC_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct EnViMacHandle EnViMacHandle;

typedef enum EnViMacActionKind {
    ENVI_MAC_PASS_THROUGH = 0,
    ENVI_MAC_HANDLED_NO_OP = 1,
    ENVI_MAC_SET_MARKED_TEXT = 2,
    ENVI_MAC_INSERT_TEXT = 3,
    ENVI_MAC_UNMARK_TEXT = 4,
    ENVI_MAC_YIELD_TO_APP = 5,
} EnViMacActionKind;

typedef struct EnViMacResult {
    EnViMacActionKind kind;
    char *text_utf8;
    size_t backspaces;
    size_t cursor_chars;
    uint64_t focus_epoch;
    uint64_t seq;
} EnViMacResult;

EnViMacHandle *envi_mac_new(uint8_t method, uint8_t modern_tone);
void envi_mac_free(EnViMacHandle *handle);
void envi_mac_set_legacy_mode(EnViMacHandle *handle, uint8_t enabled);
void envi_mac_set_smart_restore(EnViMacHandle *handle, uint8_t enabled);
char *envi_mac_convert_charset(const char *text_utf8, uint8_t mode);
void envi_mac_set_config(EnViMacHandle *handle, uint8_t method, uint8_t modern_tone);
void envi_mac_free_string(char *ptr_str);

uint64_t envi_mac_focus_changed(
    EnViMacHandle *handle,
    const char *bundle_id_utf8,
    const char *client_class_utf8
);

EnViMacResult envi_mac_handle_key(
    EnViMacHandle *handle,
    uint16_t key_code,
    uint64_t modifier_flags,
    uint32_t unicode_scalar,
    uint64_t timestamp_ms,
    uint32_t rtt_ms,
    uint8_t is_synthetic
);

EnViMacResult envi_mac_report_conflict(
    EnViMacHandle *handle,
    uint8_t conflict_code
);

char *envi_mac_export_diagnostics_json(EnViMacHandle *handle);
char *envi_mac_take_typing_report(EnViMacHandle *handle);
void envi_mac_set_auto_capitalize(EnViMacHandle *handle, uint8_t enabled);
void envi_mac_set_quick_typing(EnViMacHandle *handle, uint8_t enabled);
void envi_mac_set_esc_restore_raw(EnViMacHandle *handle, uint8_t enabled);
void envi_mac_set_macros_only(EnViMacHandle *handle, uint8_t enabled);
uint8_t envi_mac_is_key_slip(EnViMacHandle *handle, uint16_t key_code, uint64_t timestamp_ms, uint8_t is_repeat);
void envi_mac_recall_text(EnViMacHandle *handle, const char *text_utf8);

uint8_t envi_mac_add_macro(
    EnViMacHandle *handle,
    const char *trigger_utf8,
    const char *replacement_utf8
);

void envi_mac_clear_macros(EnViMacHandle *handle);

void envi_mac_set_remote_policy(
    EnViMacHandle *handle,
    uint8_t policy
);

void envi_mac_set_auto_correct(
    EnViMacHandle *handle,
    uint8_t enabled
);

void envi_mac_set_w_standalone_u_horn(
    EnViMacHandle *handle,
    uint8_t enabled
);

uint8_t envi_mac_verify_update(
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

#endif /* ENVI_MAC_H */
