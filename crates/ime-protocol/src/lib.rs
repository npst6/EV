// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `ime-protocol`: Các kiểu dữ liệu giao thức dùng chung (0 phụ thuộc ngoài) cho `EnVi`.
//!
//! Quy định ranh giới chặt giữa tầng kết nối hệ điều hành (`adapter-win`, `adapter-mac`,
//! `adapter-linux`, `adapter-mobile`) và bộ lõi tiếng Việt thuần (`core-ime`).

/// Thẻ phiên tập trung + số thứ tự đơn điệu, đồng bộ hai chiều giữa tầng OS và bộ lõi.
///
/// Tầng OS bắt buộc tăng `focus_epoch` mỗi khi đổi cửa sổ/ô nhập/con trỏ/bố cục,
/// và tăng `seq` cho từng phím gửi vào bộ lõi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EpochToken {
    /// Số thứ tự ngữ cảnh ô nhập hiện tại; đổi ô nhập hoặc click chuột phải tăng.
    pub focus_epoch: u64,
    /// Số thứ tự phím tăng dần trong phiên để phát hiện sự kiện đến trễ.
    pub seq: u64,
}

impl EpochToken {
    /// Tạo nhanh thẻ `EpochToken` từ mã ngữ cảnh và số thứ tự phím.
    #[must_use]
    pub const fn new(focus_epoch: u64, seq: u64) -> Self {
        Self { focus_epoch, seq }
    }
}

/// Chiến lược xuất chữ đang dùng cho từng ứng dụng / phiên gõ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommitMode {
    /// Chế độ gõ gạch chân gốc của hệ điều hành (TSF / IMK / IBus / Android InputConnection).
    /// Không gửi phím Backspace giả; thay chuỗi gạch chân trực tiếp tại chỗ.
    Composition,
    /// Chế độ xóa lùi có kiểm soát + chèn Unicode (được bảo vệ bởi `epoch` và trần số lần xóa).
    LegacyInject,
    /// Chế độ an toàn cho điều khiển từ xa / RDP / máy ảo: chốt âm tiết gọn, tránh xóa lùi mạnh.
    SafeCommit,
    /// Nhường hoàn toàn: bộ lõi không can thiệp (ô mật khẩu, khóa bàn phím, hoặc tự nhường khi xung đột).
    PassThrough,
}

/// Các kiểu gõ tiếng Việt được hỗ trợ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputMethod {
    Telex,
    Vni,
    Viqr,
}

/// Quy tắc đặt dấu thanh cho các vần mở (`oa`, `oe`, `uy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TonePlacement {
    /// Kiểu mới: `hoà`, `khoẻ`, `thuý` (đặt dấu lên nguyên âm thứ hai).
    Modern,
    /// Kiểu cũ: `hòa`, `khỏe`, `thúy` (đặt dấu lên nguyên âm thứ nhất).
    Classic,
}

/// Cách EnVi ứng xử khi cửa sổ đang mở là ứng dụng điều khiển từ xa / máy ảo / chia sẻ màn hình.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RemoteCommitPolicy {
    /// Nhường cho bộ gõ ở máy đích (`PassThrough` phím thô) để tránh hai bộ gõ đụng nhau.
    #[default]
    PassThroughToRemote,
    /// Tự ghép tiếng Việt tại máy này rồi chốt từng âm tiết (`SafeCommit`) khi máy đích chưa có bộ gõ.
    LocalSafeCommit,
}

/// Cấu hình chạy của bộ lõi gõ tiếng Việt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutConfig {
    pub method: InputMethod,
    pub tone_placement: TonePlacement,
    /// Trần cứng số phím Backspace giả trong một lần `LegacyInject` để không xóa lan sang từ/dòng khác.
    pub max_backspaces_cap: usize,
    /// Tự khôi phục chuỗi ASCII gốc cho từ tiếng Anh, mã lệnh, địa chỉ web.
    pub smart_restore: bool,
    /// Tự sửa lỗi gõ nhanh tiếng Việt (đảo phụ âm đầu/cuối, lặp chữ, nhầm g/gh, ng/ngh).
    pub auto_correct: bool,
    /// Trần RAM tối đa (byte) cho từ điển/gõ tắt offline (quan trọng với giới hạn 30–50 MB trên iOS).
    pub max_dict_bytes: usize,
    /// Người dùng chủ động cho phép dự phòng bằng Clipboard (không bao giờ dùng trong ô mật khẩu).
    pub clipboard_fallback_allowed: bool,
    /// Ngưỡng độ trễ khứ hồi tối đa của OS (ms) trước khi đặt lại bộ đệm ở chế độ cũ/từ xa.
    pub max_lag_ms: u32,
    /// Chính sách khi gõ vào cửa sổ điều khiển từ xa / máy ảo.
    pub remote_policy: RemoteCommitPolicy,
    /// Telex mở rộng: cho phép `w` đứng riêng ra `ư` (đầu từ hoặc phụ âm + `w` như `tw` → `tư`).
    pub w_standalone_u_horn: bool,
    /// Viết hoa chữ đầu câu (sau `. ! ?` + cách, hoặc sau Enter). Mặc định tắt: sai chỗ trong
    /// ô mã lệnh, tin nhắn viết thường.
    pub auto_capitalize: bool,
    /// Gõ nhanh: `cc`→`ch`…, `f`/`j`/`w` đầu từ → `ph`/`gi`/`qu`, `g`/`h`/`k` cuối từ → `ng`/`nh`/`ch`.
    pub quick_typing: bool,
    /// Bấm phím `ESC` khi đang gõ từ có dấu để hoàn tác 1 chạm về chuỗi phím ASCII gốc.
    pub esc_restore_raw: bool,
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
            max_dict_bytes: 512 * 1024, // Trần mặc định 512 KiB an toàn cho Keyboard Extension trên iOS
            clipboard_fallback_allowed: false,
            max_lag_ms: 250,
            remote_policy: RemoteCommitPolicy::PassThroughToRemote,
            w_standalone_u_horn: true,
            auto_capitalize: false,
            quick_typing: false,
            esc_restore_raw: false,
            macros_only: false,
        }
    }
}

/// Cờ trạng thái các phím bổ trợ đang giữ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct KeyModifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

impl KeyModifiers {
    /// Trả về `true` nếu có ít nhất một phím lệnh (`Ctrl`, `Alt` hoặc `Cmd/Win`) đang giữ.
    #[must_use]
    pub const fn has_command_modifier(self) -> bool {
        self.ctrl || self.alt || self.meta
    }
}

/// Phân loại phím logic, độc lập với mã phím vật lý của từng hệ điều hành.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    Char(char),
    Backspace,
    Enter,
    Tab,
    Escape,
    Space,
    Navigation,
    /// Phím tắt tức thì: khôi phục chữ thô gốc và chặn biến đổi lại cho từ hiện tại.
    HotkeyRevertRaw,
    /// Phím tắt tức thì: đặt lại toàn bộ bộ lõi và xóa sạch bộ đệm đang chờ.
    HotkeyPanicReset,
    Other,
}

/// Thông tin ngữ cảnh ô nhập do tầng OS quản lý và gửi kèm theo mỗi phím.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusContext {
    pub focus_epoch: u64,
    pub app_id: String,
    pub class_name: String,
    /// `true` ở ô mật khẩu, Secure Event Input trên macOS, hoặc hộp thoại UAC trên Windows.
    pub is_secure_input: bool,
    /// `true` khi nhận diện phiên điều khiển từ xa (RDP / RustDesk / AnyDesk / TeamViewer / VNC / web).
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

/// Sự kiện phím đã chuẩn hóa, gửi từ tầng OS vào `core-ime`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputEvent {
    pub epoch: EpochToken,
    pub timestamp_ms: u64,
    pub rtt_ms: u32,
    pub scan_code: u16,
    pub virtual_key: u16,
    pub key: KeyCode,
    pub modifiers: KeyModifiers,
    /// `true` nếu phím do chính EnVi phát ra (bắt buộc bỏ qua để chống lặp vô hạn).
    pub is_synthetic: bool,
}

/// Các tín hiệu xung đột do tầng OS hoặc bộ theo dõi phát hiện.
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

/// Lý do khiến bộ lõi xóa bộ đệm hoặc nhường quyền gõ cho ứng dụng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResetReason {
    WordBoundary,
    EpochMismatch,
    LagThresholdExceeded,
    BackspaceCapExceeded,
    SecureInput,
    PanicHotkey,
    ConflictAutoYield,
    SyntheticLoopGuard,
}

/// Hành động đầu ra xác định do `core-ime` trả về cho tầng OS thực thi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeAction {
    /// Nuốt phím, không xuất chữ (ví dụ bỏ qua phím phản hồi do chính mình gửi).
    NoOp,
    /// Không chặn; để hệ điều hành và ứng dụng đích tự xử lý phím thô.
    PassThrough,
    /// Chế độ gạch chân gốc: cập nhật chuỗi gạch chân tại chỗ (0 phím Backspace).
    UpdatePreedit {
        text: String,
        cursor_chars: usize,
        epoch: EpochToken,
    },
    /// Chế độ gạch chân gốc: chốt chuỗi đã hoàn chỉnh và tắt gạch chân.
    CommitComposition { text: String, epoch: EpochToken },
    /// Chế độ xóa lùi có kiểm soát: gửi tối đa `backspaces` phím xóa rồi chèn `text` Unicode.
    /// Tầng OS bắt buộc kiểm lại `epoch.focus_epoch == current_focus_epoch` trước khi bơm chữ.
    LegacyReplace {
        backspaces: usize,
        text: String,
        epoch: EpochToken,
    },
    /// Chốt an toàn cho phiên điều khiển từ xa / RDP: xuất gọn cụm chữ, tránh xóa lùi xuyên từ.
    SafeCommitText { text: String, epoch: EpochToken },
    /// Bộ lõi đã xóa bộ đệm; tầng OS cần hủy mọi lệnh xóa đang chờ của `epoch` cũ.
    ResetWord {
        reason: ResetReason,
        epoch: EpochToken,
    },
    /// Bộ lõi nhường cho ứng dụng / bộ gõ khác do xung đột hoặc phím tắt của người dùng.
    YieldToApp {
        app_id: String,
        class_name: String,
        reason: ResetReason,
        epoch: EpochToken,
    },
}

/// Một bản ghi chẩn đoán lưu trong vòng đệm cố định `RedactedRingBuffer`.
/// Mặc định mọi ký tự đều được che (`*`) để bảo vệ riêng tư tuyệt đối, chỉ giữ offline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub epoch: EpochToken,
    pub scan_code: u16,
    pub virtual_key: u16,
    pub commit_mode: CommitMode,
    pub rtt_ms: u32,
    pub conflict: ConflictSignal,
    /// Ký tự thay thế che nội dung (`'*'`) trừ khi người dùng chủ động bật gỡ lỗi cục bộ.
    pub redacted_key: char,
}

/// Vòng đệm dung lượng cố định, không cấp phát thêm bộ nhớ, phục vụ chẩn đoán an toàn riêng tư.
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
    /// Khởi tạo vòng đệm rỗng có sức chứa cố định `N` bản ghi.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: [None; N],
            head: 0,
            len: 0,
        }
    }

    /// Đẩy thêm một bản ghi chẩn đoán, tự ghi đè mục cũ nhất khi đầy.
    /// Luôn che nội dung ký tự thành `'*'` khi `redact == true`.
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

    /// Số lượng bản ghi hiện có trong vòng đệm.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Trả về `true` nếu vòng đệm chưa có bản ghi nào.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Chụp nhanh danh sách bản ghi theo đúng thứ tự thời gian (cũ nhất → mới nhất).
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

    /// Xóa trắng toàn bộ bản ghi trong vòng đệm.
    pub fn clear(&mut self) {
        self.entries = [None; N];
        self.head = 0;
        self.len = 0;
    }
}
