// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `adapter-linux`: Bộ điều khiển phiên IBus & fcitx5 (X11 + Wayland `zwp_text_input_v3`).
//!
//! Thuần Rust (`#![forbid(unsafe_code)]`): chuyển đổi mã phím XKB + mặt nạ phím bổ trợ sang
//! sự kiện `ime-protocol` và phát chỉ thị `UpdatePreeditText` / `CommitText` / `HidePreeditText`.

use core_ime::EnViEngine;
use ime_protocol::{
    CommitMode, ConflictSignal, EpochToken, FocusContext, ImeAction, InputEvent, KeyCode,
    KeyModifiers, LayoutConfig, ResetReason,
};

/// Mã phím XKB chuẩn (`xkbcommon-keysyms.h`).
pub const XKB_KEY_BACKSPACE: u32 = 0xFF08;
pub const XKB_KEY_TAB: u32 = 0xFF09;
pub const XKB_KEY_RETURN: u32 = 0xFF0D;
pub const XKB_KEY_ESCAPE: u32 = 0xFF1B;
pub const XKB_KEY_SPACE: u32 = 0x0020;
pub const XKB_KEY_HOME: u32 = 0xFF50;
pub const XKB_KEY_LEFT: u32 = 0xFF51;
pub const XKB_KEY_UP: u32 = 0xFF52;
pub const XKB_KEY_RIGHT: u32 = 0xFF53;
pub const XKB_KEY_DOWN: u32 = 0xFF54;
pub const XKB_KEY_PAGE_UP: u32 = 0xFF55;
pub const XKB_KEY_PAGE_DOWN: u32 = 0xFF56;
pub const XKB_KEY_END: u32 = 0xFF57;
pub const XKB_KEY_DELETE: u32 = 0xFFFF;

/// Giao thức máy chủ hiển thị trên Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxDisplayServer {
    Wayland,
    X11,
}

/// Khung bộ gõ Linux đang chạy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxImeFrontend {
    IBus,
    Fcitx5,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinuxKeyEvent {
    pub keysym: u32,
    pub keycode: u16,
    pub unicode_char: Option<char>,
    pub modifiers: KeyModifiers,
    pub is_release: bool,
    pub timestamp_ms: u64,
    pub rtt_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinuxDirective {
    ForwardKeyEvent,
    ConsumedNoOp,
    UpdatePreedit {
        text: String,
        cursor_chars: usize,
        visible: bool,
        epoch: EpochToken,
    },
    CommitText {
        text: String,
        epoch: EpochToken,
    },
    HidePreedit {
        reason: ResetReason,
        epoch: EpochToken,
    },
    YieldToApp {
        app_id: String,
        reason: ResetReason,
        epoch: EpochToken,
    },
}

/// Danh sách mã ứng dụng / từ khóa trình điều khiển từ xa và máy ảo trên Linux.
const REMOTE_LINUX_MARKERS: [&str; 19] = [
    "rustdesk",
    "anydesk",
    "remmina",
    "xfreerdp",
    "wlfreerdp",
    "freerdp",
    "vncviewer",
    "tigervnc",
    "realvnc",
    "vinagre",
    "krdc",
    "teamviewer",
    "parsec",
    "moonlight",
    "nomachine",
    "remotedesktop",
    "todesk",
    "sunlogin",
    "virt-viewer",
];

#[must_use]
pub fn is_remote_linux_app(app_id: &str) -> bool {
    let lower = app_id.to_ascii_lowercase();
    REMOTE_LINUX_MARKERS.iter().any(|kw| lower.contains(kw))
}

#[derive(Debug)]
pub struct LinuxSession {
    engine: EnViEngine,
    frontend: LinuxImeFrontend,
    display: LinuxDisplayServer,
    focus: FocusContext,
    next_seq: u64,
}

impl LinuxSession {
    #[must_use]
    pub fn new(
        config: LayoutConfig,
        frontend: LinuxImeFrontend,
        display: LinuxDisplayServer,
    ) -> Self {
        Self {
            engine: EnViEngine::new(config),
            frontend,
            display,
            focus: FocusContext::default(),
            next_seq: 1,
        }
    }

    #[must_use]
    pub const fn frontend(&self) -> LinuxImeFrontend {
        self.frontend
    }

    #[must_use]
    pub const fn display_server(&self) -> LinuxDisplayServer {
        self.display
    }

    #[must_use]
    pub fn engine_mut(&mut self) -> &mut EnViEngine {
        &mut self.engine
    }

    /// Gọi khi IBus `focus_in` / `set_content_type` hoặc fcitx5 `FocusInEvent` kích hoạt.
    /// `is_password`: `true` ở ô mật khẩu; `is_remote`: `true` ở cửa sổ/tab điều khiển từ xa.
    pub fn on_focus_in(&mut self, app_id: &str, is_password: bool, is_remote: bool) -> u64 {
        let effective_remote = is_remote || is_remote_linux_app(app_id);
        self.focus.focus_epoch = self.focus.focus_epoch.saturating_add(1);
        self.focus.app_id = app_id.to_owned();
        self.focus.class_name = format!("{:?}:{:?}", self.frontend, self.display);
        self.focus.is_secure_input = is_password;
        self.focus.is_remote_session = effective_remote;
        self.focus.commit_mode = if is_password {
            CommitMode::PassThrough
        } else if effective_remote {
            match self.engine.config().remote_policy {
                ime_protocol::RemoteCommitPolicy::PassThroughToRemote => CommitMode::PassThrough,
                ime_protocol::RemoteCommitPolicy::LocalSafeCommit => CommitMode::SafeCommit,
            }
        } else {
            CommitMode::Composition
        };
        self.engine.reset_word();
        self.focus.focus_epoch
    }

    pub fn on_focus_out(&mut self) -> Option<String> {
        let pending = self.engine.current_rendered().to_owned();
        self.focus.focus_epoch = self.focus.focus_epoch.saturating_add(1);
        self.engine.reset_word();
        if pending.is_empty() {
            None
        } else {
            Some(pending)
        }
    }

    /// Mở lại từ đứng trước con trỏ (đọc từ IBus surrounding-text / AT-SPI) để sửa dấu giữa từ cũ.
    /// Tuyệt đối bỏ qua khi đang ở ô mật khẩu hoặc phiên điều khiển từ xa.
    pub fn recall_word(&mut self, word: &str) -> bool {
        if self.focus.is_secure_input || self.focus.is_remote_session {
            return false;
        }
        self.engine.recall_active_word(word);
        !self.engine.current_rendered().is_empty()
    }

    pub fn process_key(&mut self, ev: &LinuxKeyEvent) -> LinuxDirective {
        // Bỏ qua sự kiện thả phím (IBus/fcitx5 gửi cả nhấn lẫn thả).
        if ev.is_release {
            return LinuxDirective::ForwardKeyEvent;
        }

        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let key = translate_xkb_keysym(ev.keysym, ev.modifiers, ev.unicode_char);
        let input = InputEvent {
            epoch: EpochToken::new(self.focus.focus_epoch, seq),
            timestamp_ms: ev.timestamp_ms,
            rtt_ms: ev.rtt_ms,
            scan_code: ev.keycode,
            virtual_key: ev.keycode,
            key,
            modifiers: ev.modifiers,
            is_synthetic: false,
        };

        Self::map_action(self.engine.process_event(&self.focus, &input))
    }

    pub fn report_conflict(&mut self, signal: ConflictSignal) -> LinuxDirective {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let epoch = EpochToken::new(self.focus.focus_epoch, seq);
        Self::map_action(self.engine.report_conflict(&self.focus, epoch, signal))
    }

    fn map_action(action: ImeAction) -> LinuxDirective {
        match action {
            ImeAction::NoOp => LinuxDirective::ConsumedNoOp,
            ImeAction::PassThrough => LinuxDirective::ForwardKeyEvent,
            ImeAction::UpdatePreedit {
                text,
                cursor_chars,
                epoch,
            } => LinuxDirective::UpdatePreedit {
                visible: !text.is_empty(),
                text,
                cursor_chars,
                epoch,
            },
            ImeAction::CommitComposition { text, epoch }
            | ImeAction::SafeCommitText { text, epoch }
            | ImeAction::LegacyReplace { text, epoch, .. } => {
                LinuxDirective::CommitText { text, epoch }
            }
            ImeAction::ResetWord { reason, epoch } => LinuxDirective::HidePreedit { reason, epoch },
            ImeAction::YieldToApp {
                app_id,
                reason,
                epoch,
                ..
            } => LinuxDirective::YieldToApp {
                app_id,
                reason,
                epoch,
            },
        }
    }
}

#[must_use]
pub fn translate_xkb_keysym(
    keysym: u32,
    modifiers: KeyModifiers,
    unicode_char: Option<char>,
) -> KeyCode {
    if modifiers.ctrl && modifiers.alt && !modifiers.meta {
        if keysym == XKB_KEY_ESCAPE {
            return KeyCode::HotkeyPanicReset;
        }
        if let Some(ch) = unicode_char {
            if ch.eq_ignore_ascii_case(&'z') {
                return KeyCode::HotkeyRevertRaw;
            }
        }
    }
    match keysym {
        XKB_KEY_BACKSPACE => KeyCode::Backspace,
        XKB_KEY_TAB => KeyCode::Tab,
        XKB_KEY_RETURN => KeyCode::Enter,
        XKB_KEY_ESCAPE => KeyCode::Escape,
        XKB_KEY_SPACE => KeyCode::Space,
        XKB_KEY_HOME | XKB_KEY_LEFT | XKB_KEY_UP | XKB_KEY_RIGHT | XKB_KEY_DOWN
        | XKB_KEY_PAGE_UP | XKB_KEY_PAGE_DOWN | XKB_KEY_END | XKB_KEY_DELETE => KeyCode::Navigation,
        _ => match unicode_char {
            Some(ch) if !ch.is_control() => KeyCode::Char(ch),
            _ => KeyCode::Other,
        },
    }
}
