// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

/* vietime_win.h - Panic-safe C-ABI header for Windows TSF / LegacyInject host. */
#ifndef VIETIME_WIN_H
#define VIETIME_WIN_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct VietImeWinHandle VietImeWinHandle;

typedef enum VietImeWinActionKind {
    VIETIME_WIN_PASS_THROUGH = 0,
    VIETIME_WIN_HANDLED_NO_OP = 1,
    VIETIME_WIN_TSF_UPDATE_COMPOSITION = 2,
    VIETIME_WIN_TSF_COMMIT_COMPOSITION = 3,
    VIETIME_WIN_LEGACY_SEND_INPUT = 4,
    VIETIME_WIN_SAFE_COMMIT_UNICODE = 5,
    VIETIME_WIN_RESET_WORD = 6,
    VIETIME_WIN_UIPI_ELEVATED_PASS_THROUGH = 7,
    VIETIME_WIN_YIELD_TO_APP = 8,
} VietImeWinActionKind;

typedef struct VietImeWinResult {
    VietImeWinActionKind kind;
    char *text_utf8;
    size_t backspaces;
    size_t cursor_chars;
    uint64_t focus_epoch;
    uint64_t seq;
} VietImeWinResult;

VietImeWinHandle *vietime_win_new(uint8_t method, uint8_t modern_tone);
void vietime_win_free(VietImeWinHandle *handle);
void vietime_win_free_string(char *ptr_str);

uint64_t vietime_win_focus_changed(
    VietImeWinHandle *handle,
    uint64_t hwnd,
    const char *process_utf8,
    const char *class_utf8,
    uint8_t tsf_available
);

VietImeWinResult vietime_win_handle_key(
    VietImeWinHandle *handle,
    uint16_t scan_code,
    uint16_t virtual_key,
    uint32_t unicode_scalar,
    uint8_t modifier_bits,
    uint64_t timestamp_ms,
    uint32_t rtt_ms,
    uint8_t is_synthetic
);

#ifdef __cplusplus
}
#endif

#endif /* VIETIME_WIN_H */
