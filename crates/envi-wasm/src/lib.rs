// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![allow(unsafe_code)]

//! `envi-wasm`: Zero-dependency WebAssembly bridge running the real Rust `core-ime` engine in browsers.

use std::cell::RefCell;

use core_ime::EnViEngine;
use ime_protocol::{
    CommitMode, EpochToken, FocusContext, ImeAction, InputEvent, InputMethod, KeyCode,
    KeyModifiers, LayoutConfig, TonePlacement,
};

struct WasmState {
    engine: EnViEngine,
    focus: FocusContext,
    seq: u64,
    /// Phần văn bản đã chốt trong cùng token (ví dụ từ đứng trước dấu câu/emoji như `việt,`).
    committed: String,
    out_buf: Vec<u8>,
}

impl WasmState {
    fn new() -> Self {
        Self {
            engine: EnViEngine::new(LayoutConfig::default()),
            focus: FocusContext {
                focus_epoch: 1,
                commit_mode: CommitMode::Composition,
                ..FocusContext::default()
            },
            seq: 1,
            committed: String::with_capacity(64),
            out_buf: Vec::with_capacity(128),
        }
    }

    fn set_output(&mut self, s: &str) {
        self.out_buf.clear();
        self.out_buf.extend_from_slice(s.as_bytes());
    }

    /// Ghi kết quả gồm phần đã chốt cộng với preedit đang gõ vào `out_buf`.
    fn sync_output(&mut self) {
        self.out_buf.clear();
        self.out_buf.extend_from_slice(self.committed.as_bytes());
        self.out_buf
            .extend_from_slice(self.engine.current_rendered().as_bytes());
    }
}

thread_local! {
    static STATE: RefCell<WasmState> = RefCell::new(WasmState::new());
}

#[no_mangle]
pub extern "C" fn envi_wasm_reset(method: u8, modern_tone: u8) {
    STATE.with(|cell| {
        let Ok(mut st) = cell.try_borrow_mut() else {
            return;
        };
        st.engine.set_config(LayoutConfig {
            method: match method {
                1 => InputMethod::Vni,
                2 => InputMethod::Viqr,
                _ => InputMethod::Telex,
            },
            tone_placement: if modern_tone == 0 {
                TonePlacement::Classic
            } else {
                TonePlacement::Modern
            },
            ..LayoutConfig::default()
        });
        st.engine.reset_word();
        st.committed.clear();
        st.out_buf.clear();
    });
}

/// Process a single word string end-to-end through real `EnViEngine` and write UTF-8 result into `out_buf`.
/// Returns byte length of result; read bytes via `envi_wasm_out_ptr()`.
#[no_mangle]
pub extern "C" fn envi_wasm_push_char(scalar: u32) -> usize {
    STATE.with(|cell| {
        let Ok(mut st) = cell.try_borrow_mut() else {
            return 0;
        };
        let Some(ch) = char::from_u32(scalar) else {
            return 0;
        };
        let key = if ch == ' ' {
            KeyCode::Space
        } else if ch == '\u{0008}' {
            KeyCode::Backspace
        } else {
            KeyCode::Char(ch)
        };
        let seq = st.seq;
        st.seq = st.seq.saturating_add(1);
        let ev = InputEvent {
            epoch: EpochToken::new(st.focus.focus_epoch, seq),
            timestamp_ms: seq * 10,
            rtt_ms: 1,
            scan_code: 0,
            virtual_key: 0,
            key,
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        };
        let focus = st.focus.clone();
        match st.engine.process_event(&focus, &ev) {
            ImeAction::CommitComposition { text, .. }
            | ImeAction::SafeCommitText { text, .. }
            | ImeAction::LegacyReplace { text, .. } => {
                st.committed.push_str(&text);
            }
            ImeAction::PassThrough => {
                if ch == '\u{0008}' {
                    st.committed.pop();
                } else {
                    st.committed.push(ch);
                }
            }
            _ => {}
        }
        st.sync_output();
        st.out_buf.len()
    })
}

/// Finalize the current word at a word boundary (Space), triggering full Smart Restore
/// (176,634 English/code exceptions) and Vietnamese Auto-Correct, returning UTF-8 byte length.
#[no_mangle]
pub extern "C" fn envi_wasm_finalize_word() -> usize {
    STATE.with(|cell| {
        let Ok(mut st) = cell.try_borrow_mut() else {
            return 0;
        };
        let seq = st.seq;
        st.seq = st.seq.saturating_add(1);
        let ev = InputEvent {
            epoch: EpochToken::new(st.focus.focus_epoch, seq),
            timestamp_ms: seq * 10,
            rtt_ms: 1,
            scan_code: 0,
            virtual_key: 0,
            key: KeyCode::Space,
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        };
        let focus = st.focus.clone();
        let fallback = st.engine.current_rendered().to_owned();
        let finalized = match st.engine.process_event(&focus, &ev) {
            ImeAction::CommitComposition { text, .. }
            | ImeAction::SafeCommitText { text, .. }
            | ImeAction::LegacyReplace { text, .. } => {
                text.strip_suffix(' ').unwrap_or(&text).to_owned()
            }
            _ => fallback,
        };
        let mut combined = st.committed.clone();
        combined.push_str(&finalized);
        st.set_output(&combined);
        st.out_buf.len()
    })
}

#[no_mangle]
pub extern "C" fn envi_wasm_out_ptr() -> *const u8 {
    STATE.with(|cell| {
        cell.try_borrow()
            .map_or(std::ptr::null(), |s| s.out_buf.as_ptr())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_word(raw: &str, finalize: bool) -> String {
        envi_wasm_reset(0, 1);
        let mut len = 0;
        for ch in raw.chars() {
            len = envi_wasm_push_char(ch as u32);
        }
        if finalize {
            len = envi_wasm_finalize_word();
        }
        let ptr = envi_wasm_out_ptr();
        // SAFETY: `ptr` trỏ vào `out_buf` vừa ghi đủ `len` byte hợp lệ trên cùng luồng.
        let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
        String::from_utf8_lossy(bytes).into_owned()
    }

    #[test]
    fn wasm_preserves_punctuation_and_emoji() {
        assert_eq!(run_word("vieetj,", false), "việt,");
        assert_eq!(run_word("chaof!", false), "chào!");
        assert_eq!(run_word("xin😀", false), "xin😀");
        assert_eq!(run_word("tieengs", true), "tiếng");
    }
}
