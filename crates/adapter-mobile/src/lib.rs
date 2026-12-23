// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `adapter-mobile`: Android `InputMethodService` & iOS Custom Keyboard Extension controller.
//!
//! Strict mobile constraints:
//! - Hard dictionary RAM ceiling (`IOS_SAFE_DICT_BYTES = 256 KiB`) to stay far below iOS
//!   Keyboard Extension Jetsam kill limits (~30–50 MB).
//! - Zero Full Access / zero network / zero clipboard dependency by default.
//! - Uses `CommitMode::Composition` (`InputConnection.setComposingText` on Android) or bounded
//!   `deleteBackward` + `insertText` delta on iOS `UITextDocumentProxy`.

pub mod ffi;

use core_ime::VietImeEngine;
use ime_protocol::{
    CommitMode, EpochToken, FocusContext, ImeAction, InputEvent, KeyCode, KeyModifiers,
    LayoutConfig,
};

/// Strict 256 KiB dictionary RAM ceiling for iOS Keyboard Extension Jetsam safety.
pub const IOS_SAFE_DICT_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobilePlatform {
    Android,
    IosExtension,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobileKey {
    Char(char),
    Backspace,
    Space,
    Return,
    RevertRaw,
}

/// Concrete directive for Android `InputConnection` or iOS `UITextDocumentProxy`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MobileDirective {
    NoOp,
    PassThrough,
    /// Android `InputConnection.setComposingText(text, 1)`.
    SetComposingText {
        text: String,
        epoch: EpochToken,
    },
    /// Android `InputConnection.commitText(text, 1)`.
    CommitText {
        text: String,
        epoch: EpochToken,
    },
    /// iOS `UITextDocumentProxy`: call `deleteBackward()` N times (bounded by `max_backspaces_cap`) then `insertText(text)`.
    IosProxyDelta {
        delete_backward_count: usize,
        insert_text: String,
        epoch: EpochToken,
    },
    /// Clear composing state (cursor jumped / field changed).
    FinishComposing {
        epoch: EpochToken,
    },
}

#[derive(Debug)]
pub struct MobileSession {
    engine: VietImeEngine,
    platform: MobilePlatform,
    focus: FocusContext,
    next_seq: u64,
}

impl MobileSession {
    /// Creates a mobile session enforcing `IOS_SAFE_DICT_BYTES` ceiling and `clipboard_fallback_allowed = false`.
    #[must_use]
    pub fn new(mut config: LayoutConfig, platform: MobilePlatform) -> Self {
        config.max_dict_bytes = config.max_dict_bytes.min(IOS_SAFE_DICT_BYTES);
        config.clipboard_fallback_allowed = false; // never require iOS Full Access
        let mode = match platform {
            MobilePlatform::Android => CommitMode::Composition,
            MobilePlatform::IosExtension => CommitMode::LegacyInject,
        };
        Self {
            engine: VietImeEngine::new(config),
            platform,
            focus: FocusContext {
                focus_epoch: 1,
                app_id: format!("{platform:?}"),
                class_name: "MobileInput".to_owned(),
                is_secure_input: false,
                is_remote_session: false,
                commit_mode: mode,
            },
            next_seq: 1,
        }
    }

    #[must_use]
    pub const fn max_dict_bytes(&self) -> usize {
        self.engine.config().max_dict_bytes
    }

    /// Called on `onStartInput` (Android) or `textDidChange` / `viewWillAppear` (iOS).
    pub fn on_input_field_changed(&mut self, is_password_field: bool) -> u64 {
        self.focus.focus_epoch = self.focus.focus_epoch.saturating_add(1);
        self.focus.is_secure_input = is_password_field;
        self.engine.reset_word();
        self.focus.focus_epoch
    }

    pub fn on_tap(&mut self, key: MobileKey, timestamp_ms: u64) -> MobileDirective {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let mapped = match key {
            MobileKey::Char(c) => KeyCode::Char(c),
            MobileKey::Backspace => KeyCode::Backspace,
            MobileKey::Space => KeyCode::Space,
            MobileKey::Return => KeyCode::Enter,
            MobileKey::RevertRaw => KeyCode::HotkeyRevertRaw,
        };
        let ev = InputEvent {
            epoch: EpochToken::new(self.focus.focus_epoch, seq),
            timestamp_ms,
            rtt_ms: 1,
            scan_code: 0,
            virtual_key: 0,
            key: mapped,
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        };

        match self.engine.process_event(&self.focus, &ev) {
            ImeAction::NoOp => MobileDirective::NoOp,
            ImeAction::PassThrough => MobileDirective::PassThrough,
            ImeAction::UpdatePreedit { text, epoch, .. } => {
                MobileDirective::SetComposingText { text, epoch }
            }
            ImeAction::CommitComposition { text, epoch }
            | ImeAction::SafeCommitText { text, epoch } => {
                MobileDirective::CommitText { text, epoch }
            }
            ImeAction::LegacyReplace {
                backspaces,
                text,
                epoch,
            } => match self.platform {
                MobilePlatform::IosExtension => MobileDirective::IosProxyDelta {
                    delete_backward_count: backspaces,
                    insert_text: text,
                    epoch,
                },
                MobilePlatform::Android => MobileDirective::CommitText { text, epoch },
            },
            ImeAction::ResetWord { epoch, .. } | ImeAction::YieldToApp { epoch, .. } => {
                MobileDirective::FinishComposing { epoch }
            }
        }
    }
}
