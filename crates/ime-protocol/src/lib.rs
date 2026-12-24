// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `ime-protocol`: Shared zero-dependency protocol types for `vietime-rs`.
//!
//! Defines the strict boundary between OS adapters (`adapter-win`, `adapter-mac`,
//! `adapter-linux`, `adapter-mobile`) and the pure Vietnamese engine (`core-ime`).

/// Monotonic focus + sequence token synchronized two-way between OS adapter and engine.
///
/// The OS adapter MUST increment `focus_epoch` on every HWND/view/caret/layout change
/// and increment `seq` on every dispatched keystroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EpochToken {
    pub focus_epoch: u64,
    pub seq: u64,
}

impl EpochToken {
    #[must_use]
    pub const fn new(focus_epoch: u64, seq: u64) -> Self {
        Self { focus_epoch, seq }
    }
}

/// Active output strategy negotiated per-app / per-session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommitMode {
    /// Native OS composition (TSF / IMK / IBus / Android InputConnection).
    /// Zero synthetic backspaces; preedit is replaced in place.
    Composition,
    /// Controlled legacy backspace + Unicode injection (guarded by epoch + cap).
    LegacyInject,
    /// Remote/RDP/VM safe mode: commits buffered syllable on boundary or avoids aggressive backspaces.
    SafeCommit,
    /// Pass-through: engine yields completely (passwords, secure input, or conflict auto-yield).
    PassThrough,
}

/// Supported Vietnamese input methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputMethod {
    Telex,
    Vni,
    Viqr,
}

/// Vietnamese tone placement style for open diphthongs (`oa`, `oe`, `uy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TonePlacement {
    /// Modern / new orthography (kiểu mới): `hoà`, `khoẻ`, `thuý` (tone on 2nd vowel).
    Modern,
    /// Classic / old orthography (kiểu cũ): `hòa`, `khỏe`, `thúy` (tone on 1st vowel).
    Classic,
}

/// How EV behaves when the active foreground window is a Remote Desktop / VM / screen-share client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RemoteCommitPolicy {
    /// Yield to the remote host's IME (`PassThrough` raw keys) so local and remote IMEs never collide.
    #[default]
    PassThroughToRemote,
    /// Compose locally and emit full syllable chunks (`SafeCommit`) for clean remote hosts without a Vietnamese IME.
    LocalSafeCommit,
}

/// Engine runtime configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutConfig {
    pub method: InputMethod,
    pub tone_placement: TonePlacement,
    /// Hard upper bound on synthetic backspaces allowed in a single `LegacyInject` action.
    /// Prevents runaway deletion across words or lines.
    pub max_backspaces_cap: usize,
    /// Enable automatic raw-ASCII restore for English/code/URL tokens.
    pub smart_restore: bool,
    /// Enable deterministic Vietnamese fast-typing auto-correction (transposed codas/onsets, doubled chars, g/gh, ng/ngh).
    pub auto_correct: bool,
    /// Hard RAM ceiling in bytes for offline dictionary/macro store (critical for iOS 30–50MB extension cap).
    pub max_dict_bytes: usize,
    /// Explicit user opt-in for clipboard fallback (never used in secure input).
    pub clipboard_fallback_allowed: bool,
    /// Maximum tolerated OS round-trip latency (ms) before resetting composition in legacy/remote mode.
    pub max_lag_ms: u32,
    /// Behavior when typing into Remote Desktop / VM / screen-share windows.
    pub remote_policy: RemoteCommitPolicy,
    /// Telex extended: allow standalone `w` -> `ư` (leading `w` or consonant+`w` like `tw` -> `tư`).
    pub w_standalone_u_horn: bool,
    /// Viết hoa chữ đầu câu (sau `. ! ?` + cách, hoặc sau Enter). Mặc định tắt: sai chỗ trong
    /// ô mã lệnh, tin nhắn viết thường.
    pub auto_capitalize: bool,
    /// Gõ nhanh: `cc`→`ch`…, `f`/`j`/`w` đầu từ → `ph`/`gi`/`qu`, `g`/`h`/`k` cuối từ → `ng`/`nh`/`ch`.
    pub quick_typing: bool,
    /// Đang ở chế độ tiếng Anh nhưng vẫn bung gõ tắt: chữ giữ nguyên, không đặt dấu.
    pub macros_only: bool,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            method: InputMethod::Telex,
            tone_placement: TonePlacement::Modern,
            max_backspaces_cap: 16,
            smart_restore: true,
            auto_correct: true,
            max_dict_bytes: 512 * 1024, // 512 KiB safe default for iOS Keyboard Extension
            clipboard_fallback_allowed: false,
            max_lag_ms: 250,
            remote_policy: RemoteCommitPolicy::PassThroughToRemote,
            w_standalone_u_horn: true,
            auto_capitalize: false,
            quick_typing: false,
            macros_only: false,
        }
    }
}

/// Modifier key bitflags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct KeyModifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

impl KeyModifiers {
    #[must_use]
    pub const fn has_command_modifier(self) -> bool {
        self.ctrl || self.alt || self.meta
    }
}

/// Logical key classification independent of OS virtual key codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    Char(char),
    Backspace,
    Enter,
    Tab,
    Escape,
    Space,
    Navigation,
    /// Instant hotkey: restore raw ASCII and block re-transform for current word.
    HotkeyRevertRaw,
    /// Instant hotkey: toggle bypass (`PassThrough`) for current app profile.
    HotkeyToggleAppBypass,
    /// Instant hotkey: hard reset engine + clear pending buffers.
    HotkeyPanicReset,
    Other,
}

/// Focus metadata owned by the OS adapter and passed alongside every input event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusContext {
    pub focus_epoch: u64,
    pub app_id: String,
    pub class_name: String,
    /// True for password fields, macOS Secure Event Input, Windows UAC/password edits.
    pub is_secure_input: bool,
    /// True when host detects RDP / RustDesk / AnyDesk / TeamViewer / VNC / browser remote.
    pub is_remote_session: bool,
    pub commit_mode: CommitMode,
}

impl Default for FocusContext {
    fn default() -> Self {
        Self {
            focus_epoch: 1,
            app_id: String::new(),
            class_name: String::new(),
            is_secure_input: false,
            is_remote_session: false,
            commit_mode: CommitMode::Composition,
        }
    }
}

/// Normalized input event delivered from an OS adapter to `core-ime`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputEvent {
    pub epoch: EpochToken,
    pub timestamp_ms: u64,
    pub rtt_ms: u32,
    pub scan_code: u16,
    pub virtual_key: u16,
    pub key: KeyCode,
    pub modifiers: KeyModifiers,
    /// True if the event originated from our own synthetic injection (must be ignored to prevent loops).
    pub is_synthetic: bool,
}

/// Conflict signals detected by OS adapter or editor telemetry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConflictSignal {
    None,
    PreeditOverlap,
    DuplicateChar,
    SwallowedTone,
    HighLatencyMs(u32),
    EpochDrift,
    ClipboardSequenceMismatch,
}

/// Reason why the engine reset or yielded control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResetReason {
    WordBoundary,
    EpochMismatch,
    LagThresholdExceeded,
    BackspaceCapExceeded,
    SecureInput,
    PanicHotkey,
    AppBypassToggled,
    ConflictAutoYield,
    SyntheticLoopGuard,
}

/// Deterministic output action returned by `core-ime` to the OS adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeAction {
    /// Consume event without emitting text (e.g., synthetic echo ignored).
    NoOp,
    /// Do not intercept; let the OS / target app handle the raw keystroke.
    PassThrough,
    /// Native composition mode: update active preedit string in place (0 backspaces).
    UpdatePreedit {
        text: String,
        cursor_chars: usize,
        epoch: EpochToken,
    },
    /// Native composition mode: commit finalized text and clear preedit.
    CommitComposition { text: String, epoch: EpochToken },
    /// Controlled legacy injection: send bounded `backspaces` then Unicode `text`.
    /// Adapter MUST re-verify `epoch.focus_epoch == current_focus_epoch` before injecting.
    LegacyReplace {
        backspaces: usize,
        text: String,
        epoch: EpochToken,
    },
    /// Remote/RDP safe commit: emit text chunk without destructive cross-word backspaces.
    SafeCommitText { text: String, epoch: EpochToken },
    /// Engine cleared its buffer; adapter must cancel any queued backspaces for older epochs.
    ResetWord {
        reason: ResetReason,
        epoch: EpochToken,
    },
    /// Engine yielded to host app/IME due to conflict or user bypass hotkey.
    YieldToApp {
        app_id: String,
        class_name: String,
        reason: ResetReason,
        epoch: EpochToken,
    },
}

/// Single diagnostic entry stored in the fixed-size `RedactedRingBuffer`.
/// Characters are redacted by default (privacy-first, offline-only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub epoch: EpochToken,
    pub scan_code: u16,
    pub virtual_key: u16,
    pub commit_mode: CommitMode,
    pub rtt_ms: u32,
    pub conflict: ConflictSignal,
    /// Redacted placeholder (`'*'`) unless explicit local debug opt-in is enabled.
    pub redacted_key: char,
}

/// Fixed-capacity ring buffer with zero dynamic growth for privacy-safe diagnostics.
#[derive(Debug, Clone)]
pub struct RedactedRingBuffer<const N: usize> {
    entries: [Option<DiagnosticEntry>; N],
    head: usize,
    len: usize,
}

impl<const N: usize> Default for RedactedRingBuffer<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> RedactedRingBuffer<N> {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: [None; N],
            head: 0,
            len: 0,
        }
    }

    /// Push a diagnostic entry, overwriting the oldest when full.
    /// Always redacts character content when `redact == true`.
    pub fn push(&mut self, mut entry: DiagnosticEntry, redact: bool) {
        if N == 0 {
            return;
        }
        if redact {
            entry.redacted_key = '*';
        }
        let slot = (self.head + self.len) % N;
        if self.len == N {
            self.entries[self.head] = Some(entry);
            self.head = (self.head + 1) % N;
        } else {
            self.entries[slot] = Some(entry);
            self.len += 1;
        }
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Snapshot entries in chronological order (oldest -> newest).
    #[must_use]
    pub fn snapshot(&self) -> Vec<DiagnosticEntry> {
        let mut out = Vec::with_capacity(self.len);
        if N == 0 {
            return out;
        }
        for i in 0..self.len {
            let idx = (self.head + i) % N;
            if let Some(entry) = self.entries[idx] {
                out.push(entry);
            }
        }
        out
    }

    pub fn clear(&mut self) {
        self.entries = [None; N];
        self.head = 0;
        self.len = 0;
    }
}
