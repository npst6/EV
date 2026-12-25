// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Bộ điều khiển phiên Windows thuần Rust (TSF / `LegacyInject` có kiểm soát).

use core_ime::EnViEngine;
use ime_protocol::{
    CommitMode, ConflictSignal, EpochToken, FocusContext, ImeAction, InputEvent, KeyCode,
    KeyModifiers, LayoutConfig, ResetReason,
};

use crate::win_os::{WinElevationState, WinHostStubProbe, WinOsProbe};

/// Mã phím ảo chuẩn của Win32 (`WinUser.h`).
pub const VK_BACK: u16 = 0x08;
pub const VK_TAB: u16 = 0x09;
pub const VK_RETURN: u16 = 0x0D;
pub const VK_ESCAPE: u16 = 0x1B;
pub const VK_SPACE: u16 = 0x20;
pub const VK_PRIOR: u16 = 0x21;
pub const VK_NEXT: u16 = 0x22;
pub const VK_END: u16 = 0x23;
pub const VK_HOME: u16 = 0x24;
pub const VK_LEFT: u16 = 0x25;
pub const VK_UP: u16 = 0x26;
pub const VK_RIGHT: u16 = 0x27;
pub const VK_DOWN: u16 = 0x28;
pub const VK_DELETE: u16 = 0x2E;

/// Danh sách tên tệp tiến trình điều khiển từ xa / máy ảo đã biết trên Windows.
const REMOTE_WIN_PROCESSES: [&str; 17] = [
    "mstsc.exe",
    "msrdc.exe",
    "rustdesk.exe",
    "anydesk.exe",
    "teamviewer.exe",
    "vncviewer.exe",
    "parsecd.exe",
    "moonlight.exe",
    "vmware.exe",
    "virtualboxvm.exe",
    "ultraviewer_desktop.exe",
    "wfica32.exe",
    "strwinclt.exe",
    "nxplayer.exe",
    "todesk.exe",
    "sunloginclient.exe",
    "deskin.exe",
];

/// Từ khóa con để bắt thêm bản portable hoặc đổi tên (vd `rustdesk-1.3.exe`).
const REMOTE_WIN_KEYWORDS: [&str; 16] = [
    "rustdesk",
    "anydesk",
    "teamviewer",
    "vncviewer",
    "tigervnc",
    "realvnc",
    "parsec",
    "splashtop",
    "ultraviewer",
    "todesk",
    "sunlogin",
    "remotedesktop",
    "deskin",
    "nomachine",
    "moonlight",
    "citrix",
];

#[must_use]
pub fn is_remote_win_process(process_name: &str) -> bool {
    if REMOTE_WIN_PROCESSES
        .iter()
        .any(|known| process_name.eq_ignore_ascii_case(known))
    {
        return true;
    }
    let lower = process_name.to_ascii_lowercase();
    REMOTE_WIN_KEYWORDS.iter().any(|kw| lower.contains(kw))
}

/// Thông tin ngữ cảnh ô nhập trích từ cửa sổ đang chọn (HWND / TSF).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WinFocusInfo {
    pub hwnd: u64,
    pub process_name: String,
    pub class_name: String,
    /// `true` khi chạy trong tiến trình qua TSF `ITfTextInputProcessorEx` (không bị chặn bởi UIPI).
    pub tsf_available: bool,
}

/// Sự kiện phím Win32 đã chuẩn hóa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WinKeyEvent {
    pub scan_code: u16,
    pub virtual_key: u16,
    pub unicode_char: Option<char>,
    pub modifiers: KeyModifiers,
    pub timestamp_ms: u64,
    pub rtt_ms: u32,
    pub is_synthetic: bool,
}

/// Kế hoạch dán dự phòng qua Clipboard: tầng OS bắt buộc đối chiếu `expected_seq_before == GetClipboardSequenceNumber()`
/// trước khi khôi phục lại nội dung Clipboard cũ của người dùng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardFallbackPlan {
    pub text: String,
    pub expected_seq_before: u32,
    pub epoch: EpochToken,
}

/// Chỉ thị cụ thể để TSF DLL hoặc tiến trình khay hệ thống Windows thực thi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WinDirective {
    PassThrough,
    HandledNoOp,
    /// TSF `ITfComposition`: cập nhật chuỗi gạch chân tại chỗ (0 phím Backspace).
    TsfUpdateComposition {
        text: String,
        cursor_chars: usize,
        epoch: EpochToken,
    },
    /// TSF `ITfComposition`: chốt chuỗi hoàn chỉnh và kết thúc gạch chân.
    TsfCommitComposition {
        text: String,
        epoch: EpochToken,
    },
    /// `SendInput` có kiểm soát: gửi tối đa `backspaces` phím xóa rồi bơm chuỗi `KEYEVENTF_UNICODE`.
    /// Tầng host bắt buộc kiểm lại `epoch.focus_epoch == current_focus_epoch` trước khi bơm phím.
    LegacySendInput {
        backspaces: usize,
        text: String,
        epoch: EpochToken,
    },
    /// Chốt an toàn cho điều khiển từ xa / RDP (bơm cụm Unicode, tránh xóa lùi xuyên từ).
    SafeCommitUnicode {
        text: String,
        epoch: EpochToken,
    },
    /// Dự phòng dán Clipboard (`Ctrl+V`) có khóa khi người dùng bật và không phải ô mật khẩu.
    ClipboardPaste(ClipboardFallbackPlan),
    /// Xóa chuỗi gạch chân TSF / hủy các lệnh xóa lùi đang chờ.
    ResetWord {
        reason: ResetReason,
        epoch: EpochToken,
    },
    /// Cửa sổ đích chạy quyền cao hơn và không có TSF; cảnh báo và nhường phím an toàn.
    UipiElevatedPassThrough {
        hwnd: u64,
        process_name: String,
    },
    YieldToApp {
        process_name: String,
        class_name: String,
        reason: ResetReason,
        epoch: EpochToken,
    },
}

#[derive(Debug)]
pub struct WinSession<P: WinOsProbe = WinHostStubProbe> {
    engine: EnViEngine,
    probe: P,
    focus: FocusContext,
    active_hwnd: u64,
    tsf_available: bool,
    next_seq: u64,
    /// Focus có thể vừa sang ô khác (Tab, Enter, Esc, click): kiểm ô mật khẩu ở phím kế tiếp.
    recheck_secure: bool,
    /// Đoạn gõ gần nhất, chỉ trong RAM cho tới khi người dùng bấm lưu.
    typing_log: envi_runtime::TypingRecorder,
}

impl WinSession<WinHostStubProbe> {
    #[must_use]
    pub fn new(config: LayoutConfig) -> Self {
        Self::with_probe(config, WinHostStubProbe)
    }
}

impl<P: WinOsProbe> WinSession<P> {
    #[must_use]
    pub fn with_probe(config: LayoutConfig, probe: P) -> Self {
        Self {
            engine: EnViEngine::new(config),
            probe,
            focus: FocusContext::default(),
            active_hwnd: 0,
            tsf_available: true,
            next_seq: 1,
            recheck_secure: false,
            typing_log: envi_runtime::TypingRecorder::default(),
        }
    }

    #[must_use]
    pub const fn focus_epoch(&self) -> u64 {
        self.focus.focus_epoch
    }

    #[must_use]
    pub const fn active_commit_mode(&self) -> CommitMode {
        self.focus.commit_mode
    }

    /// Đặt lại bộ đệm từ đang gõ (vd khi click chuột hoặc bấm phím di chuyển con trỏ).
    pub fn reset_word(&mut self) {
        self.recheck_secure = true;
        self.engine.reset_word();
    }

    /// Nạp đoạn chữ đứng trước con trỏ (đọc từ UIA) để người dùng click vào giữa từ cũ rồi xóa/sửa dấu.
    /// Tuyệt đối bỏ qua khi đang ở ô mật khẩu hoặc phiên điều khiển từ xa.
    pub fn recall_text_before_caret(&mut self, text: &str) {
        if self.focus.is_secure_input || self.focus.is_remote_session {
            return;
        }
        self.engine.recall_text_before_caret(text);
    }

    /// Cập nhật nóng kiểu gõ / kiểu đặt dấu / chính sách điều khiển từ xa.
    pub fn set_config(&mut self, config: LayoutConfig) {
        self.engine.reset_word();
        self.engine.set_config(config);
        if self.focus.is_remote_session && !self.focus.is_secure_input {
            self.focus.commit_mode = match self.engine.config().remote_policy {
                ime_protocol::RemoteCommitPolicy::PassThroughToRemote => CommitMode::PassThrough,
                ime_protocol::RemoteCommitPolicy::LocalSafeCommit => CommitMode::SafeCommit,
            };
        }
    }

    /// Tính lại chế độ chèn chữ (`commit_mode`) theo trạng thái ô mật khẩu, phiên từ xa và TSF hiện tại.
    fn recompute_commit_mode(&mut self) {
        self.focus.commit_mode = if self.focus.is_secure_input {
            CommitMode::PassThrough
        } else if self.focus.is_remote_session {
            match self.engine.config().remote_policy {
                ime_protocol::RemoteCommitPolicy::PassThroughToRemote => CommitMode::PassThrough,
                ime_protocol::RemoteCommitPolicy::LocalSafeCommit => CommitMode::SafeCommit,
            }
        } else if self.tsf_available {
            CommitMode::Composition
        } else {
            CommitMode::LegacyInject
        };
    }

    /// Gọi khi đổi cửa sổ / ô nhập (`WM_SETFOCUS` / `EVENT_SYSTEM_FOREGROUND` / TSF `OnSetFocus`).
    pub fn on_focus_changed(&mut self, info: &WinFocusInfo) -> u64 {
        self.focus.focus_epoch = self.focus.focus_epoch.saturating_add(1);
        self.active_hwnd = info.hwnd;
        self.tsf_available = info.tsf_available;
        self.focus.app_id = info.process_name.clone();
        self.focus.class_name = info.class_name.clone();
        self.focus.is_secure_input = self.probe.is_password_control(info.hwnd, &info.class_name);

        self.focus.is_remote_session = is_remote_win_process(&info.process_name);
        self.recompute_commit_mode();

        self.engine.reset_word();
        if self.focus.is_secure_input {
            self.typing_log.clear();
        } else {
            self.typing_log.record('◎', 0, "");
        }
        self.focus.focus_epoch
    }

    /// Process a Win32 key-down event.
    pub fn handle_key(&mut self, ev: &WinKeyEvent) -> WinDirective {
        // UIPI / Elevation guard: if not inside TSF and foreground window is elevated, never drop/hang keys.
        if !self.tsf_available
            && self.probe.elevation_state(self.active_hwnd) == WinElevationState::BlockedByUipi
        {
            self.engine.reset_word();
            return WinDirective::UipiElevatedPassThrough {
                hwnd: self.active_hwnd,
                process_name: self.focus.app_id.clone(),
            };
        }

        // Re-check password control only when focus could have moved (Tab / Enter / Escape),
        // avoiding 4 Win32 syscalls (`GetGUIThreadInfo`, `GetClassNameW`, `GetWindowLongW`) on
        // every regular letter keystroke.
        // Lúc chính phím Tab / Enter / Esc tới, focus còn ở ô cũ nên phải kiểm thêm ở phím sau.
        let moves_focus = matches!(ev.virtual_key, VK_TAB | VK_RETURN | VK_ESCAPE);
        if std::mem::replace(&mut self.recheck_secure, moves_focus) || moves_focus {
            let now_secure = self
                .probe
                .is_password_control(self.active_hwnd, &self.focus.class_name);
            if now_secure != self.focus.is_secure_input {
                self.focus.is_secure_input = now_secure;
                // Tính lại `commit_mode` khi rời khỏi ô mật khẩu trong cùng HWND để không bị kẹt PassThrough mãi.
                self.recompute_commit_mode();
            }
        }

        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);

        let key = translate_win_key(ev.virtual_key, ev.modifiers, ev.unicode_char);
        let input = InputEvent {
            epoch: EpochToken::new(self.focus.focus_epoch, seq),
            timestamp_ms: ev.timestamp_ms,
            rtt_ms: ev.rtt_ms,
            scan_code: ev.scan_code,
            virtual_key: ev.virtual_key,
            key,
            modifiers: ev.modifiers,
            is_synthetic: ev.is_synthetic,
        };

        let action = self.engine.process_event(&self.focus, &input);
        let directive = self.map_action(action);
        self.log_stroke(key, ev.modifiers, &directive);
        directive
    }

    /// Cùng cách ghi với bản Mac để một ca kiểm phát lại được lỗi của cả hai.
    fn log_stroke(&mut self, key: KeyCode, modifiers: KeyModifiers, directive: &WinDirective) {
        if self.focus.is_secure_input {
            self.typing_log.clear();
            return;
        }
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
            WinDirective::LegacySendInput {
                backspaces, text, ..
            } => {
                let mut shown = text.clone();
                // Enter / Tab không nằm trong chữ chèn lại mà được gửi riêng sau đó.
                if matches!(key, KeyCode::Enter | KeyCode::Tab) {
                    shown.extend(typed);
                }
                self.typing_log.record(token, *backspaces, &shown);
            }
            WinDirective::HandledNoOp | WinDirective::TsfUpdateComposition { .. } => {
                self.typing_log.record(token, 0, "");
            }
            _ => {
                let deleted = usize::from(token == '<');
                let shown = typed.map(String::from).unwrap_or_default();
                self.typing_log.record(token, deleted, &shown);
            }
        }
    }

    /// Lấy đoạn gõ gần nhất rồi quên ngay; rỗng nếu chưa có gì.
    #[must_use]
    pub fn take_typing_report(&mut self) -> String {
        let report = self.typing_log.report();
        self.typing_log.clear();
        report
    }

    /// Gọi khi con trỏ ở ô mật khẩu mà bộ gõ không nhận phím.
    pub fn clear_typing_log(&mut self) {
        self.typing_log.clear();
    }

    /// Build a clipboard fallback plan ONLY if explicitly opted in AND not in secure/password input.
    /// Returns `None` if disallowed.
    #[must_use]
    pub fn plan_clipboard_fallback(
        &self,
        text: &str,
        epoch: EpochToken,
    ) -> Option<ClipboardFallbackPlan> {
        if !self.engine.config().clipboard_fallback_allowed || self.focus.is_secure_input {
            return None;
        }
        Some(ClipboardFallbackPlan {
            text: text.to_owned(),
            expected_seq_before: self.probe.clipboard_sequence_number(),
            epoch,
        })
    }

    /// Verify before restoring previous clipboard contents that no user copy happened in between.
    #[must_use]
    pub fn can_restore_clipboard(&self, expected_after_write_seq: u32) -> bool {
        self.probe.clipboard_sequence_number() == expected_after_write_seq
    }

    pub fn report_conflict(&mut self, signal: ConflictSignal) -> WinDirective {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let epoch = EpochToken::new(self.focus.focus_epoch, seq);
        let action = self.engine.report_conflict(&self.focus, epoch, signal);
        self.map_action(action)
    }

    #[must_use]
    pub fn engine_mut(&mut self) -> &mut EnViEngine {
        &mut self.engine
    }

    #[must_use]
    pub fn export_diagnostics_json(&self) -> String {
        let entries = self.engine.diagnostic_snapshot();
        let mut out = String::from("[");
        for (i, e) in entries.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"epoch\":{},\"seq\":{},\"vk\":{},\"rtt_ms\":{},\"mode\":\"{:?}\",\"conflict\":\"{:?}\"}}",
                e.epoch.focus_epoch, e.epoch.seq, e.virtual_key, e.rtt_ms, e.commit_mode, e.conflict
            ));
        }
        out.push(']');
        out
    }

    fn map_action(&self, action: ImeAction) -> WinDirective {
        match action {
            ImeAction::NoOp => WinDirective::HandledNoOp,
            ImeAction::PassThrough => WinDirective::PassThrough,
            ImeAction::UpdatePreedit {
                text,
                cursor_chars,
                epoch,
            } => WinDirective::TsfUpdateComposition {
                text,
                cursor_chars,
                epoch,
            },
            ImeAction::CommitComposition { text, epoch } => {
                WinDirective::TsfCommitComposition { text, epoch }
            }
            ImeAction::LegacyReplace {
                backspaces,
                text,
                epoch,
            } => WinDirective::LegacySendInput {
                backspaces,
                text,
                epoch,
            },
            ImeAction::SafeCommitText { text, epoch } => {
                WinDirective::SafeCommitUnicode { text, epoch }
            }
            ImeAction::ResetWord { reason, epoch } => WinDirective::ResetWord { reason, epoch },
            ImeAction::YieldToApp {
                app_id,
                class_name,
                reason,
                epoch,
            } => WinDirective::YieldToApp {
                process_name: app_id,
                class_name,
                reason,
                epoch,
            },
        }
    }
}

#[must_use]
pub fn translate_win_key(vk: u16, modifiers: KeyModifiers, unicode_char: Option<char>) -> KeyCode {
    if modifiers.ctrl && modifiers.alt && !modifiers.meta {
        if vk == VK_ESCAPE {
            return KeyCode::HotkeyPanicReset;
        }
        if let Some(ch) = unicode_char {
            if ch.eq_ignore_ascii_case(&'z') {
                return KeyCode::HotkeyRevertRaw;
            }
        }
    }
    match vk {
        VK_BACK => KeyCode::Backspace,
        VK_RETURN => KeyCode::Enter,
        VK_TAB => KeyCode::Tab,
        VK_SPACE => KeyCode::Space,
        VK_ESCAPE => KeyCode::Escape,
        VK_PRIOR | VK_NEXT | VK_END | VK_HOME | VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN
        | VK_DELETE => KeyCode::Navigation,
        _ => match unicode_char {
            Some(' ') => KeyCode::Space,
            Some('\r' | '\n') => KeyCode::Enter,
            Some('\t') => KeyCode::Tab,
            Some('\u{0008}') => KeyCode::Backspace,
            Some(ch) if !ch.is_control() => KeyCode::Char(ch),
            _ => KeyCode::Other,
        },
    }
}
