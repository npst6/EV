// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `core-ime`: Bộ lõi gõ tiếng Việt thuần Rust, không phụ thuộc thư viện ngoài.

pub mod autocorrect;
pub mod charset;
pub mod dictionary;
pub mod en_dict_generated;
pub mod engine;
pub mod hardware;
pub mod held_key;
pub mod smart_restore;
pub mod tables;
pub mod vn_dict_generated;

pub use autocorrect::autocorrect_vietnamese_word;
pub use hardware::{HardwareTier, HardwareTuning};
pub use held_key::{HeldKey, KeyPress};
pub use vn_dict_generated::is_valid_vietnamese_syllable;

pub use charset::{
    invert_case_vietnamese, strip_vietnamese_diacritics, tcvn3_to_unicode, to_lowercase_vietnamese,
    to_title_case_vietnamese, to_uppercase_vietnamese, transform_vietnamese_text, unicode_to_tcvn3,
    unicode_to_vni_windows, vni_windows_to_unicode,
};
pub use dictionary::{BoundedDictionary, DictError};
pub use engine::{EnViEngine, MAX_WORD_CHARS};
pub use tables::{
    compose_vowel, decompose_vowel, find_vowel_nucleus_indices, select_tone_target,
    toggle_d_stroke, Tone, VowelBase,
};
