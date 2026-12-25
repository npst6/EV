// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Pure-Rust macOS Input Method Kit (IMK) session controller.
//!
//! Zero `unsafe` code: translates macOS `NSEvent` keyCode + modifier flags + client bundle ID
//! into `ime_protocol` events, enforces `focus_epoch` monotonicity on client/view transitions,
//! auto-switches to `SafeCommit` for known remote-desktop apps, and yields immediately when
//! macOS Secure Event Input is active.

use core_ime::EnViEngine;
use ime_protocol::{
    CommitMode, ConflictSignal, EpochToken, FocusContext, ImeAction, InputEvent, KeyCode,
    KeyModifiers, LayoutConfig, ResetReason,
};

use crate::secure_input::{MacCarbonSecureInput, SecureInputDetector};

/// Standard macOS virtual key codes (`HIToolbox/Events.h`).
pub const KVK_ANSI_Z: u16 = 0x06;
pub const KVK_RETURN: u16 = 0x24;
pub const KVK_TAB: u16 = 0x30;
pub const KVK_SPACE: u16 = 0x31;
pub const KVK_DELETE: u16 = 0x33;
pub const KVK_ESCAPE: u16 = 0x35;
pub const KVK_FORWARD_DELETE: u16 = 0x75;
pub const KVK_LEFT_ARROW: u16 = 0x7B;
pub const KVK_RIGHT_ARROW: u16 = 0x7C;
pub const KVK_DOWN_ARROW: u16 = 0x7D;
pub const KVK_UP_ARROW: u16 = 0x7E;
pub const KVK_HOME: u16 = 0x73;
pub const KVK_END: u16 = 0x77;
pub const KVK_PAGE_UP: u16 = 0x74;
pub const KVK_PAGE_DOWN: u16 = 0x79;

/// Standard `NSEventModifierFlags` bitmasks (AppKit).
pub const NS_MOD_SHIFT: u64 = 1 << 17;
pub const NS_MOD_CONTROL: u64 = 1 << 18;
pub const NS_MOD_OPTION: u64 = 1 << 19;
pub const NS_MOD_COMMAND: u64 = 1 << 20;

/// Known macOS remote-desktop / VM / screen-share client bundle IDs.
const REMOTE_DESKTOP_BUNDLES: [&str; 24] = [
    "com.microsoft.rdc.macos",
    "com.microsoft.rdc.osx",
    "com.microsoft.rdc.mac",
    "com.microsoft.rdc.macos.beta",
    "com.carriez.rustdesk",
    "com.carriez.flutter_hbb",
    "com.rustdesk.RustDesk",
    "com.philandro.anydesk",
    "com.teamviewer.TeamViewer",
    "com.realvnc.vncviewer",
    "org.tigervnc.tigervnc",
    "com.apple.ScreenSharing",
    "tv.parsec.www",
    "com.moonlight-stream.Moonlight",
    "com.utmapp.UTM",
    "com.parallels.desktop.console",
    "com.vmware.fusion",
    "org.virtualbox.app.VirtualBoxVM",
    "com.citrix.receiver.icaviewer.mac",
    "com.splashtop.Splashtop-Business",
    "com.p5sys.jump.mac.viewer",
    "com.nomachine.nxdock",
    "com.todesk.mac",
    "com.oray.sunlogin.macclient",
];

/// Substring keywords catching renamed/regional/PWA remote-desktop bundle IDs (e.g. `com.carriez.rustdesk`).
const REMOTE_DESKTOP_BUNDLE_KEYWORDS: [&str; 15] = [
    "rustdesk",
    "anydesk",
    "teamviewer",
    "remotedesktop",
    "screensharing",
    "vncviewer",
    "tigervnc",
    "realvnc",
    "parsec",
    "splashtop",
    "nomachine",
    "moonlight",
    "ultraviewer",
    "todesk",
    "sunlogin",
];

/// Returns `true` if `bundle_id` belongs to a known remote desktop / VM / screen-share client.
#[must_use]
pub fn is_remote_desktop_bundle(bundle_id: &str) -> bool {
    if REMOTE_DESKTOP_BUNDLES
        .iter()
        .any(|known| bundle_id.eq_ignore_ascii_case(known))
    {
        return true;
    }
    let lower = bundle_id.to_ascii_lowercase();
    REMOTE_DESKTOP_BUNDLE_KEYWORDS
        .iter()
        .any(|kw| lower.contains(kw))
}

/// Normalized macOS keystroke passed from `IMKInputController::handleEvent(_:client:)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacKeyEvent {
    pub key_code: u16,
    pub modifier_flags: u64,
    /// First Unicode scalar from `NSEvent.characters` (if any).
    pub unicode_char: Option<char>,
    pub timestamp_ms: u64,
    pub rtt_ms: u32,
    pub is_synthetic: bool,
}

/// Concrete directive for the Swift/ObjC `IMKInputController` host to execute on `IMKTextInput`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacImkDirective {
    /// Return `false` from `handleEvent` so macOS / target app processes the keystroke natively.
    PassThrough,
    /// Return `true` from `handleEvent` without mutating client text.
    HandledNoOp,
    /// Call `client.setMarkedText(text, selectionRange: (cursor_chars, 0), replacementRange: NSNotFound)`.
    SetMarkedText {
        text: String,
        cursor_chars: usize,
        epoch: EpochToken,
    },
    /// Call `client.insertText(text, replacementRange: NSNotFound)` (clears marked text atomically).
    InsertText {
        backspaces: usize,
        text: String,
        epoch: EpochToken,
    },
    /// Call `client.setMarkedText("", ...)` / clear composition without injecting text.
    UnmarkText {
        reason: ResetReason,
        epoch: EpochToken,
    },
    /// Auto-yielded or bypassed for this app; clear composition and return `false` (`PassThrough`).
    YieldToApp {
        bundle_id: String,
        reason: ResetReason,
        epoch: EpochToken,
    },
}

/// Translate macOS `NSEvent` modifiers into `ime_protocol::KeyModifiers`.
#[must_use]
pub const fn translate_mac_modifiers(flags: u64) -> KeyModifiers {
    KeyModifiers {
        shift: (flags & NS_MOD_SHIFT) != 0,
        ctrl: (flags & NS_MOD_CONTROL) != 0,
        alt: (flags & NS_MOD_OPTION) != 0,
        meta: (flags & NS_MOD_COMMAND) != 0,
    }
}

/// Translate macOS `kVK_*` keyCode + `NSEvent.characters` into `ime_protocol::KeyCode`.
#[must_use]
pub fn translate_mac_key(
    key_code: u16,
    modifiers: KeyModifiers,
    unicode_char: Option<char>,
) -> KeyCode {
    // Instant hotkeys:
    // - Ctrl+Option+Z -> RevertRaw (match both physical keycode `0x06` and `'z'` because macOS Option+Z yields `Ω`)
    // - Ctrl+Option+Esc -> PanicReset
    if modifiers.ctrl && modifiers.alt && !modifiers.meta {
        if key_code == KVK_ESCAPE {
            return KeyCode::HotkeyPanicReset;
        }
        if key_code == KVK_ANSI_Z {
            return KeyCode::HotkeyRevertRaw;
        }
        if let Some(ch) = unicode_char {
            if ch.eq_ignore_ascii_case(&'z') {
                return KeyCode::HotkeyRevertRaw;
            }
        }
    }

    match key_code {
        KVK_DELETE => KeyCode::Backspace,
        KVK_RETURN => KeyCode::Enter,
        KVK_TAB => KeyCode::Tab,
        KVK_SPACE => KeyCode::Space,
        KVK_ESCAPE => KeyCode::Escape,
        KVK_LEFT_ARROW | KVK_RIGHT_ARROW | KVK_UP_ARROW | KVK_DOWN_ARROW | KVK_HOME | KVK_END
        | KVK_PAGE_UP | KVK_PAGE_DOWN | KVK_FORWARD_DELETE => KeyCode::Navigation,
        _ => match unicode_char {
            Some(ch) if !ch.is_control() => KeyCode::Char(ch),
            _ => KeyCode::Other,
        },
    }
}

/// Stateful macOS IMK session wrapping `EnViEngine` and a `SecureInputDetector`.
#[derive(Debug)]
pub struct MacImkSession<D: SecureInputDetector = MacCarbonSecureInput> {
    engine: EnViEngine,
    secure_detector: D,
    focus: FocusContext,
    prefer_legacy_inject: bool,
    next_seq: u64,
    held_key: core_ime::HeldKey,
    /// Đoạn gõ gần nhất, chỉ trong RAM cho tới khi người dùng bấm lưu.
    typing_log: envi_runtime::TypingRecorder,
}

impl MacImkSession<MacCarbonSecureInput> {
    #[must_use]
    pub fn new(config: LayoutConfig) -> Self {
        Self::with_detector(config, MacCarbonSecureInput)
    }
}

impl<D: SecureInputDetector> MacImkSession<D> {
    #[must_use]
    pub fn with_detector(config: LayoutConfig, secure_detector: D) -> Self {
        Self {
            engine: EnViEngine::new(config),
            secure_detector,
            focus: FocusContext {
                focus_epoch: 1,
                app_id: String::new(),
                class_name: "IMKTextInput".to_owned(),
                is_secure_input: false,
                is_remote_session: false,
                commit_mode: CommitMode::Composition,
            },
            prefer_legacy_inject: false,
            next_seq: 1,
            held_key: core_ime::HeldKey::default(),
            typing_log: envi_runtime::TypingRecorder::default(),
        }
    }

    /// Enable controlled `LegacyInject` mode for macOS Menu-Bar `CGEventTap` host
    /// (still guarded by `focus_epoch`, `max_backspaces_cap`, `Carbon::IsSecureEventInputEnabled`, and RDP `SafeCommit`).
    pub fn set_legacy_inject_mode(&mut self, enabled: bool) {
        self.prefer_legacy_inject = enabled;
        if !self.focus.is_remote_session {
            self.focus.commit_mode = if enabled {
                CommitMode::LegacyInject
            } else {
                CommitMode::Composition
            };
        }
        self.engine.reset_word();
    }

    /// Nhịp lặp do giữ phím lỡ tay; app gọi cho mọi phím chữ rồi bỏ những nhịp này.
    pub fn is_key_slip(&mut self, key: u32, now_ms: u64, is_repeat: bool) -> bool {
        self.held_key.press(key, now_ms, is_repeat) == core_ime::KeyPress::Slip
    }

    #[must_use]
    pub const fn focus_epoch(&self) -> u64 {
        self.focus.focus_epoch
    }

    #[must_use]
    pub fn active_bundle_id(&self) -> &str {
        &self.focus.app_id
    }

    #[must_use]
    pub fn current_preedit(&self) -> &str {
        self.engine.current_rendered()
    }

    #[must_use]
    pub const fn engine(&self) -> &EnViEngine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut EnViEngine {
        &mut self.engine
    }

    /// Export redacted diagnostics from `RedactedRingBuffer` as offline JSON (zero raw text).
    #[must_use]
    pub fn export_diagnostics_json(&self) -> String {
        let entries = self.engine.diagnostic_snapshot();
        let mut out = String::from("[");
        for (i, e) in entries.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"epoch\":{},\"seq\":{},\"vk\":{},\"mode\":\"{:?}\",\"rtt_ms\":{},\"conflict\":\"{:?}\",\"key\":\"{}\"}}",
                e.epoch.focus_epoch,
                e.epoch.seq,
                e.virtual_key,
                e.commit_mode,
                e.rtt_ms,
                e.conflict,
                e.redacted_key
            ));
        }
        out.push(']');
        out
    }

    /// Update input method / tone placement / remote policy live.
    pub fn recall_text_before_caret(&mut self, text: &str) {
        self.engine.recall_text_before_caret(text);
    }

    /// App Mac gọi lại hàm này mỗi lần tab trình duyệt đổi tiêu đề: cấu hình không đổi thì phải giữ từ
    /// đang gõ, nếu không `tieengs` ra `tiêngs`.
    pub fn set_config(&mut self, config: LayoutConfig) {
        if *self.engine.config() == config {
            return;
        }
        self.engine.reset_word();
        self.engine.set_config(config);
        if self.focus.is_remote_session {
            self.focus.commit_mode = match self.engine.config().remote_policy {
                ime_protocol::RemoteCommitPolicy::PassThroughToRemote => CommitMode::PassThrough,
                ime_protocol::RemoteCommitPolicy::LocalSafeCommit => {
                    if self.prefer_legacy_inject {
                        CommitMode::LegacyInject
                    } else {
                        CommitMode::SafeCommit
                    }
                }
            };
        }
    }

    /// Called on `IMKInputController::activateServer(_:)` / client switch / mouse caret move.
    /// Monotonically bumps `focus_epoch` and resets any uncommitted syllable cleanly.
    pub fn on_focus_changed(&mut self, bundle_id: &str, client_class: &str) -> u64 {
        crate::secure_input::invalidate_secure_input_cache();
        self.focus.focus_epoch = self.focus.focus_epoch.saturating_add(1);
        self.focus.app_id = bundle_id.to_owned();
        self.focus.class_name = if client_class.is_empty() {
            "IMKTextInput".to_owned()
        } else {
            client_class.to_owned()
        };
        let is_remote = is_remote_desktop_bundle(bundle_id);
        self.focus.is_remote_session = is_remote;
        self.focus.commit_mode = if is_remote {
            match self.engine.config().remote_policy {
                ime_protocol::RemoteCommitPolicy::PassThroughToRemote => CommitMode::PassThrough,
                ime_protocol::RemoteCommitPolicy::LocalSafeCommit => {
                    if self.prefer_legacy_inject {
                        CommitMode::LegacyInject
                    } else {
                        CommitMode::SafeCommit
                    }
                }
            }
        } else if self.prefer_legacy_inject {
            CommitMode::LegacyInject
        } else {
            CommitMode::Composition
        };
        self.focus.is_secure_input = self.secure_detector.is_secure_input_enabled();
        self.engine.reset_word();
        if self.focus.is_secure_input {
            self.typing_log.clear();
        } else {
            self.typing_log.record('◎', 0, "");
        }
        self.focus.focus_epoch
    }

    /// Called on `IMKInputController::commitComposition(_:)` or `deactivateServer(_:)`.
    /// Returns any buffered preedit text that should be flushed via `insertText`, then resets.
    pub fn flush_and_deactivate(&mut self) -> Option<String> {
        let pending = self.engine.current_rendered().to_owned();
        self.focus.focus_epoch = self.focus.focus_epoch.saturating_add(1);
        self.engine.reset_word();
        if pending.is_empty() {
            None
        } else {
            Some(pending)
        }
    }

    /// Handle a single macOS key-down event from `IMKInputController::handleEvent(_:client:)`.
    pub fn handle_key(&mut self, event: &MacKeyEvent) -> MacImkDirective {
        let modifiers = translate_mac_modifiers(event.modifier_flags);
        let key = translate_mac_key(event.key_code, modifiers, event.unicode_char);
        if matches!(key, KeyCode::Tab | KeyCode::Enter | KeyCode::Escape) {
            crate::secure_input::invalidate_secure_input_cache();
        }
        // Re-check macOS Secure Event Input on every keystroke (password field may activate mid-app).
        self.focus.is_secure_input = self.secure_detector.is_secure_input_enabled();

        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);

        let input_event = InputEvent {
            epoch: EpochToken::new(self.focus.focus_epoch, seq),
            timestamp_ms: event.timestamp_ms,
            rtt_ms: event.rtt_ms,
            scan_code: event.key_code,
            virtual_key: event.key_code,
            key,
            modifiers,
            is_synthetic: event.is_synthetic,
        };

        let action = self.engine.process_event(&self.focus, &input_event);
        let directive = Self::map_action(action);
        self.log_stroke(key, modifiers, &directive);
        directive
    }

    fn log_stroke(&mut self, key: KeyCode, modifiers: KeyModifiers, directive: &MacImkDirective) {
        if self.focus.is_secure_input {
            self.typing_log.clear();
            return;
        }
        // Ký hiệu phím và chữ mà phím đó tự gõ ra khi được cho đi thẳng.
        let (token, typed) = match key {
            _ if modifiers.has_command_modifier() => ('⌘', None),
            KeyCode::Char(c) => (c, Some(c)),
            KeyCode::Space => (' ', Some(' ')),
            KeyCode::Enter => ('⏎', Some('\n')),
            KeyCode::Tab => ('⇥', Some('\t')),
            KeyCode::Backspace => ('<', None),
            _ => ('←', None),
        };
        match directive {
            MacImkDirective::InsertText {
                backspaces, text, ..
            } => {
                // Enter / Tab được phát lại sau chữ chèn (xem EnViMenuBarMain).
                let mut shown = text.clone();
                if matches!(key, KeyCode::Enter | KeyCode::Tab) {
                    shown.extend(typed);
                }
                self.typing_log.record(token, *backspaces, &shown);
            }
            MacImkDirective::HandledNoOp | MacImkDirective::SetMarkedText { .. } => {
                self.typing_log.record(token, 0, "");
            }
            _ => {
                let deleted = usize::from(token == '<');
                let shown = typed.map(String::from).unwrap_or_default();
                self.typing_log.record(token, deleted, &shown);
            }
        }
    }

    /// Đoạn gõ gần nhất để người dùng lưu lại khi gặp lỗi; rỗng nếu chưa có.
    #[must_use]
    pub fn typing_report(&self) -> String {
        self.typing_log.report()
    }

    pub fn clear_typing_log(&mut self) {
        self.typing_log.clear();
    }

    /// Report an IMK client conflict (e.g. Electron/Chrome canvas preedit overlap or duplicate char).
    pub fn report_conflict(&mut self, signal: ConflictSignal) -> MacImkDirective {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let epoch = EpochToken::new(self.focus.focus_epoch, seq);
        let action = self.engine.report_conflict(&self.focus, epoch, signal);
        Self::map_action(action)
    }

    fn map_action(action: ImeAction) -> MacImkDirective {
        match action {
            ImeAction::NoOp => MacImkDirective::HandledNoOp,
            ImeAction::PassThrough => MacImkDirective::PassThrough,
            ImeAction::UpdatePreedit {
                text,
                cursor_chars,
                epoch,
            } => MacImkDirective::SetMarkedText {
                text,
                cursor_chars,
                epoch,
            },
            ImeAction::CommitComposition { text, epoch }
            | ImeAction::SafeCommitText { text, epoch } => MacImkDirective::InsertText {
                backspaces: 0,
                text,
                epoch,
            },
            ImeAction::LegacyReplace {
                backspaces,
                text,
                epoch,
            } => MacImkDirective::InsertText {
                backspaces,
                text,
                epoch,
            },
            ImeAction::ResetWord { reason, epoch } => MacImkDirective::UnmarkText { reason, epoch },
            ImeAction::YieldToApp {
                app_id,
                reason,
                epoch,
                ..
            } => MacImkDirective::YieldToApp {
                bundle_id: app_id,
                reason,
                epoch,
            },
        }
    }
}
