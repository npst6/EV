//! Tiện ích dùng chung đa nền tảng cho EnVi (macOS, Windows, Linux).
//!
//! Tập trung tại một chỗ:
//! - Bộ phân tích cấu hình JSON theo RFC-8259 (hỗ trợ giải mã `\uXXXX` và dự phòng `.bak`)
//!   để cả 3 hệ điều hành đọc/ghi cấu hình giống hệt nhau.
//! - Phân tích và khớp phím tắt chuyển `V <-> E` (`alt+z`, `opt+z`, `ctrl+shift`, ...).
//! - Nhận diện cửa sổ/trình duyệt điều khiển từ xa và bộ nhớ tiêu đề phiên.
//! - Sinh mã định danh ngẫu nhiên theo tiến trình để gắn dấu phím tự phát (chống giả mạo).

use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

use ime_protocol::LayoutConfig;

mod config_json;
pub use config_json::{
    json_escape, load_config_with_backup, parse_config_json, parse_json_bool, parse_json_int,
    parse_json_string, parse_json_string_array, parse_json_string_map, save_config_atomic,
    serialize_config, top_level_entries,
};

mod hotkey;
pub use hotkey::ToggleHotkey;

mod interface;
pub use interface::{Appearance, UiLanguage};

mod recorder;
pub use recorder::TypingRecorder;

mod screen_audit;
pub use screen_audit::{compare_screen_word, MismatchKind, ScreenAuditEvent, ScreenMismatchLog};

mod update;
pub use update::{verify_update, verify_update_trusted, TRUSTED_PUBLIC_KEYS, UPDATE_PUBLIC_KEY};

mod linux_secret;
pub use linux_secret::{
    hmac_sha256, linux_secret_key_path, load_linux_secret_key, seal_linux_private, sha256,
    unseal_linux_private, LINUX_SEALED_PREFIX, LINUX_SECRET_KEY_LEN,
};

/// Tính chuỗi băm SHA-256 dạng hex chữ thường (64 ký tự) thuần Rust, không phụ thuộc ngoài.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    let digest = sha256(data);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Cấu hình chạy chung trên máy tính, đọc từ `config.json` (tự dự phòng `config.json.bak`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnViRuntimeConfig {
    /// Phiên bản lược đồ cấu hình để nâng cấp an toàn về sau.
    pub schema_version: u32,
    /// Cấu hình bộ lõi gõ (kiểu gõ, đặt dấu, khôi phục tiếng Anh, tự sửa, điều khiển từ xa).
    pub engine: LayoutConfig,
    /// Cờ bật/tắt gõ tiếng Việt hiện tại.
    pub vietnamese_enabled: bool,
    /// Cờ bật/tắt tính năng gõ tắt (macro).
    pub macro_enabled: bool,
    /// Cờ bật/tắt tự cập nhật ngầm.
    pub auto_update: bool,
    /// Hủy gợi ý thanh địa chỉ Chrome/Edge/Safari trước khi gửi Backspace xóa lùi.
    pub fix_autocomplete: bool,
    /// Phím tắt toàn cục chuyển đổi Việt ↔ Anh.
    pub toggle_hotkey: ToggleHotkey,
    /// Danh sách cặp `từ tắt -> nội dung thay thế`.
    pub macros: BTreeMap<String, String>,
    /// Danh sách tên tiến trình / ứng dụng luôn gõ tiếng Anh thô.
    pub bypass_apps: Vec<String>,
    /// Tự tắt bộ gõ tiếng Việt khác khi EnVi chạy (chủ dự án chốt 25/12).
    pub quit_rivals: bool,
    /// Tên máy điều khiển từ xa người dùng khai báo (vd: `MacBook`, `B660M`) để nhận diện tab web.
    pub remote_hosts: Vec<String>,
    /// Ngôn ngữ cửa sổ Cài đặt và menu.
    pub ui_language: UiLanguage,
    /// Sáng / Tối của cửa sổ Cài đặt.
    pub appearance: Appearance,
    /// Gõ tắt vẫn chạy khi đang để tiếng Anh.
    pub macro_in_english: bool,
    /// Kêu một tiếng khi chuyển Việt – Anh.
    pub toggle_sound: bool,
    /// Tự mở khi đăng nhập máy.
    pub launch_at_login: bool,
    /// Phần riêng tư đã mã hóa bằng khóa của hệ điều hành (Windows); rỗng là chưa mã hóa hoặc đã mở.
    pub sealed: String,
}

impl EnViRuntimeConfig {
    /// Đưa cài đặt gõ vào bộ lõi. Mọi hệ điều hành gọi chung hàm này: 25/12/2026 Windows và Linux chép tay
    /// từng dòng nên bỏ sót hai tính năng.
    pub fn apply_engine_settings(&self, cfg: &mut LayoutConfig) {
        cfg.method = self.engine.method;
        cfg.tone_placement = self.engine.tone_placement;
        cfg.smart_restore = self.engine.smart_restore;
        cfg.auto_correct = self.engine.auto_correct;
        cfg.auto_capitalize = self.engine.auto_capitalize;
        cfg.quick_typing = self.engine.quick_typing;
        cfg.esc_restore_raw = self.engine.esc_restore_raw;
        cfg.remote_policy = self.engine.remote_policy;
        cfg.w_standalone_u_horn = self.engine.w_standalone_u_horn;
    }

    /// Đang để tiếng Anh nhưng vẫn phải theo dõi phím để thay từ tắt.
    pub fn expands_macros_in_english(&self) -> bool {
        self.macro_in_english && self.macro_enabled && !self.macros.is_empty()
    }
}

impl Default for EnViRuntimeConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            engine: LayoutConfig::default(),
            vietnamese_enabled: true,
            macro_enabled: true,
            auto_update: true,
            fix_autocomplete: false,
            toggle_hotkey: ToggleHotkey::CtrlShift,
            macros: BTreeMap::new(),
            bypass_apps: Vec::new(),
            quit_rivals: true,
            remote_hosts: Vec::new(),
            ui_language: UiLanguage::Auto,
            appearance: Appearance::System,
            macro_in_english: false,
            toggle_sound: false,
            launch_at_login: true,
            sealed: String::new(),
        }
    }
}

/// Sinh mã định danh ngẫu nhiên khác 0 cho từng tiến trình để đánh dấu phím do EnVi tự phát.
///
/// Trộn PID, dấu thời gian nano giây và địa chỉ ngăn xếp qua SplitMix64 để ứng dụng ngoài không đoán được.
pub fn generate_synthetic_nonce() -> u64 {
    let pid = u64::from(std::process::id());
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0x9E37_79B9_7F4A_7C15, |d| d.as_nanos() as u64);
    let addr = (&pid as *const u64) as usize as u64;
    let mut z = pid.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(nanos) ^ addr.rotate_left(17);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    // Giữ khác 0 và nằm gọn trong miền dương 31-bit dùng chung cho cả 32-bit và 64-bit.
    let masked = z & 0x7FFF_FFFF;
    if masked == 0 {
        0x4556_0001
    } else {
        masked
    }
}

/// Cụm từ tiêu đề trình duyệt chắc chắn là trang điều khiển máy từ xa.
/// Cố ý loại trừ các từ chung chung dễ nhầm với Google Search, Notion, Slack hay tin nhắn.
pub const REMOTE_TITLE_MARKERS: &[&str] = &[
    "chrome remote desktop",
    "remotedesktop.google.com",
    "máy tính từ xa của chrome",
];

/// Trả về `true` nếu tiêu đề cửa sổ trình duyệt khớp rõ ràng trang điều khiển từ xa.
pub fn title_is_remote_session(title: &str) -> bool {
    let lower = title.to_lowercase();
    REMOTE_TITLE_MARKERS.iter().any(|m| lower.contains(m))
}

/// Tên miền chính xác của các dịch vụ điều khiển từ xa trên web (chỉ so phần tên miền).
const REMOTE_WEB_EXACT_HOSTS: &[&str] = &[
    "remotedesktop.google.com",
    "windows365.microsoft.com",
    "client.wvd.microsoft.com",
    "rdweb.wvd.microsoft.com",
    "web.rustdesk.com",
    "my.anydesk.com",
    "web.teamviewer.com",
    "web.parsec.app",
    "app.parsec.app",
];

/// Đuôi tên miền của các dịch vụ điều khiển từ xa trên web (chỉ đối chiếu trên hostname).
const REMOTE_WEB_HOST_SUFFIXES: &[&str] = &[".kasmweb.com", ".meshcentral.com", ".splashtop.com"];

/// Chỉ trả `true` khi `raw_url` có tên miền thuộc dịch vụ điều khiển từ xa chuyên biệt.
/// Không nhận nhầm kết quả tìm kiếm Google, GitHub hay đoạn trò chuyện.
pub fn url_is_remote_desktop(raw_url: &str) -> bool {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() || trimmed.contains(char::is_whitespace) {
        return false;
    }
    let after_scheme = if let Some(rest) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
    {
        rest
    } else if trimmed.contains("://") {
        return false;
    } else {
        trimmed
    };
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    let host_only = authority
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host_only.is_empty() || !host_only.contains('.') {
        return false;
    }
    if REMOTE_WEB_EXACT_HOSTS.contains(&host_only.as_str()) {
        return true;
    }
    REMOTE_WEB_HOST_SUFFIXES
        .iter()
        .any(|suf| host_only.ends_with(suf))
}

/// Trả về `true` nếu tiêu đề trình duyệt quá chung chung, không nên ghi nhớ làm tên máy từ xa.
pub fn is_generic_browser_title(title: &str) -> bool {
    matches!(
        title.trim().to_lowercase().as_str(),
        "" | "google chrome"
            | "chrome"
            | "new tab"
            | "thẻ mới"
            | "safari"
            | "microsoft edge"
            | "brave"
            | "arc"
            | "firefox"
            | "untitled"
    )
}

/// Bộ nhớ giới hạn dung lượng lưu tiêu đề các tab điều khiển từ xa đã kết nối (vd: `MacBook`, `B660M`).
#[derive(Debug, Default, Clone)]
pub struct RemoteTabMemory {
    known_titles: BTreeSet<String>,
}

impl RemoteTabMemory {
    /// Số tiêu đề máy từ xa tối đa được ghi nhớ trong một phiên chạy.
    pub const MAX_TITLES: usize = 32;

    /// Tạo bộ nhớ tiêu đề tab từ xa rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ghi nhớ tiêu đề tab máy từ xa hợp lệ (tự xóa làm mới khi vượt `MAX_TITLES`).
    pub fn remember(&mut self, title: &str) {
        let trimmed = title.trim();
        if trimmed.len() < 2 || trimmed.len() > 80 || is_generic_browser_title(trimmed) {
            return;
        }
        if self.known_titles.len() >= Self::MAX_TITLES {
            self.known_titles.clear();
        }
        self.known_titles.insert(trimmed.to_owned());
    }

    /// Kiểm tra `title` có phải trang điều khiển từ xa hoặc tên máy đã nhớ trước đó không.
    pub fn is_remote(&self, title: &str) -> bool {
        let trimmed = title.trim();
        title_is_remote_session(trimmed) || self.known_titles.contains(trimmed)
    }
}

/// Đọc `EnViRuntimeConfig` từ `config_path`, tự động lùi về `config.json.bak` nếu tệp chính hỏng/thiếu.
/// Trạng thái gõ khi chuyển sang một app. App chưa được nhớ luôn về tiếng Việt (24/12):
/// giữ trạng thái của app trước làm tiếng Anh "lây" sang app khác.
pub fn vietnamese_for_app(remembered: Option<bool>, default: bool) -> bool {
    remembered.unwrap_or(default)
}

/// Chưa chèn được sự kiện nào (cửa sổ khác giành focus, UIPI) thì không nuốt phím thật.
pub fn swallow_original_key(events_sent: u32) -> bool {
    events_sent > 0
}

/// Windows lặng lẽ gỡ hook xử lý quá lâu: hệ thống vẫn nhận thao tác mà hook không còn được gọi.
/// So theo hiệu quay vòng vì tick 32-bit tràn sau 49 ngày.
pub fn hook_looks_dead(last_input_tick: u32, last_hook_tick: u32) -> bool {
    let behind = last_input_tick.wrapping_sub(last_hook_tick);
    behind > 2_000 && behind < u32::MAX / 2
}

/// Phân tích thẻ phiên bản chặt dạng `vX.Y.Z` / `X.Y.Z` (từ chối định dạng lạ để chèn URL an toàn).
pub fn parse_semver_tag(tag: &str) -> Option<(u32, u32, u32)> {
    let t = tag.trim();
    let t = t.strip_prefix('v').unwrap_or(t);
    let mut it = t.split('.');
    let mut next = || -> Option<u32> {
        let p = it.next()?;
        if p.is_empty() || p.len() > 6 || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        p.parse().ok()
    };
    let v = (next()?, next()?, next()?);
    if it.next().is_some() {
        return None;
    }
    Some(v)
}

/// Trả về `true` nếu bản `remote` (vd `v1.0.12`) mới hơn hẳn bản `local` (vd `1.0.11`).
pub fn is_newer_version(remote: &str, local: &str) -> bool {
    match (parse_semver_tag(remote), parse_semver_tag(local)) {
        (Some(r), Some(l)) => r > l,
        _ => false,
    }
}

/// Đọc ô văn bản nhiều dòng dạng `từ tắt = nội dung` thành bảng gõ tắt.
pub fn parse_macro_lines(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            if !k.is_empty() && !v.is_empty() && !k.contains(char::is_whitespace) {
                out.insert(k.to_owned(), v.to_owned());
            }
        }
    }
    out
}

/// Ô soạn gõ tắt chỉ có một dòng mỗi mục: mục nào người dùng không sửa thì giữ nguyên chỗ xuống dòng cũ.
pub fn merge_macro_lines(text: &str, old: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut out = parse_macro_lines(text);
    for (key, value) in &mut out {
        if let Some(kept) = old.get(key) {
            if one_line(kept).trim() == value.as_str() {
                value.clone_from(kept);
            }
        }
    }
    out
}

fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

/// FNV-1a của tên tệp chạy các bộ gõ khác; mã nguồn không ghi tên sản phẩm của bên khác.
const RIVAL_IME_EXES: &[u64] = &[
    0x0369_c84b_db4f_20fa,
    0x24fe_ae90_8e6d_2280,
    0x234d_e500_8430_a669,
    0x0791_facf_d52e_c2a0,
    0x1719_9054_e6a2_9210,
    0x4749_97c4_c43c_5f98,
    0x7682_048d_534c_2b4c,
    0x638c_1165_40f3_f40a,
];

/// Chỉ khớp đúng tên đã biết: Windows không cho biết app nào đang móc bàn phím, đoán thì dễ tắt nhầm.
pub fn is_rival_ime_exe(exe: &str) -> bool {
    let lower = exe.to_ascii_lowercase();
    let name = lower
        .strip_suffix(".exe")
        .unwrap_or(&lower)
        .trim_end_matches(|c: char| c.is_ascii_digit());
    let name = name.strip_suffix("arm").unwrap_or(name);
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    RIVAL_IME_EXES.contains(&hash)
}

/// Định dạng bảng gõ tắt thành các dòng `từ tắt = nội dung` nối bằng `\r\n` (cho ô nhập Win32).
pub fn format_macro_lines(macros: &BTreeMap<String, String>) -> String {
    macros
        .iter()
        .map(|(k, v)| format!("{k} = {}", one_line(v)))
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Đọc danh sách nhiều dòng: cắt khoảng trắng, bỏ dòng rỗng và trùng lặp (không phân biệt hoa/thường).
pub fn parse_list_lines(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if !t.is_empty() && !out.iter().any(|e| e.eq_ignore_ascii_case(t)) {
            out.push(t.to_owned());
        }
    }
    out
}

/// Các hậu tố tên trình duyệt cần cắt bỏ để lấy lại tiêu đề trang (tên máy đích).
const BROWSER_TITLE_SUFFIXES: &[&str] = &[
    "google chrome",
    "microsoft edge",
    "microsoft\u{200b} edge",
    "brave",
    "mozilla firefox",
    "firefox",
    "opera",
    "vivaldi",
    "cốc cốc",
    "coc coc",
    "arc",
    "chromium",
];

/// Cắt hậu tố kiểu ` - Google Chrome` ở cuối tiêu đề cửa sổ trình duyệt.
pub fn host_from_browser_title(title: &str) -> String {
    let mut t = title.trim();
    for sep in [" - ", " — ", " – "] {
        if let Some((head, tail)) = t.rsplit_once(sep) {
            let tail_l = tail.trim().to_lowercase();
            if BROWSER_TITLE_SUFFIXES.iter().any(|s| tail_l == *s) {
                t = head.trim();
                break;
            }
        }
    }
    t.to_owned()
}

/// Trả về `true` nếu tiêu đề tab (đã bỏ tên trình duyệt) khớp chính xác tên máy từ xa đã khai báo.
pub fn title_matches_remote_host(title: &str, hosts: &[String]) -> bool {
    let base = host_from_browser_title(title);
    if base.chars().count() < 2 {
        return false;
    }
    let base_l = base.to_lowercase();
    hosts.iter().any(|h| {
        let h = h.trim();
        h.chars().count() >= 2 && h.to_lowercase() == base_l
    })
}

#[cfg(test)]
mod tests;
