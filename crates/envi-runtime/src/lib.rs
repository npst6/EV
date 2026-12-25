//! Shared cross-platform runtime helpers for EnVi (macOS, Windows, Linux).
//!
//! Centralizes:
//! - RFC-8259 string-aware JSON configuration parsing (with `\uXXXX` Unicode escape decoding
//!   and rolling `.bak` fallback) so all platforms share identical config semantics.
//! - Customizable `V <-> E` toggle hotkey parsing & matching (`alt+z`, `opt+z`, `ctrl+shift`,
//!   `ctrl+shift+z`, `ctrl+shift+e`, `ctrl+opt+e`, `cmd+shift+e`).
//! - Remote Desktop title/browser detection & session title memory (0-conflict across Win/Mac/Linux).
//! - Per-process random synthetic event nonce generation (prevents static tag spoofing).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use ime_protocol::{InputMethod, LayoutConfig, RemoteCommitPolicy, TonePlacement};

mod recorder;
pub use recorder::TypingRecorder;

mod update;
pub use update::{verify_update, UPDATE_PUBLIC_KEY};

/// Shared desktop runtime configuration loaded from `config.json` (with `.json.bak` fallback).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnViRuntimeConfig {
    /// Configuration schema version for safe future migrations.
    pub schema_version: u32,
    /// Core IME engine configuration (method, tone, smart restore, auto-correct, remote policy).
    pub engine: LayoutConfig,
    /// Whether Vietnamese input is currently active.
    pub vietnamese_enabled: bool,
    /// Whether text expansion macros are enabled.
    pub macro_enabled: bool,
    /// Whether silent background auto-update is enabled.
    pub auto_update: bool,
    /// Cancel Chromium/Edge/Safari address-bar autocomplete before synthetic backspaces.
    pub fix_autocomplete: bool,
    /// Customizable global `V <-> E` toggle hotkey identifier.
    pub toggle_hotkey: ToggleHotkey,
    /// Macro trigger -> replacement pairs.
    pub macros: BTreeMap<String, String>,
    /// Process / app identifiers where EnVi always passes through raw English.
    pub bypass_apps: Vec<String>,
    /// Tự tắt bộ gõ tiếng Việt khác khi EnVi chạy (chủ dự án chốt 25/12).
    pub quit_rivals: bool,
    /// User-declared remote desktop host names (e.g. `MacBook`, `B660M`). A browser tab whose
    /// title (minus the browser suffix) equals one of these is treated as a remote session.
    pub remote_hosts: Vec<String>,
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
        cfg.remote_policy = self.engine.remote_policy;
        cfg.w_standalone_u_horn = self.engine.w_standalone_u_horn;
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
            sealed: String::new(),
        }
    }
}

/// Cross-platform `V <-> E` global toggle hotkey presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleHotkey {
    /// `Ctrl + Shift` (modifier-only tap) — familiar default on Windows/macOS.
    CtrlShift,
    /// `Alt + Z` (Windows/Linux) / `Option + Z` (macOS).
    AltZ,
    /// `Ctrl + Shift + Z`.
    CtrlShiftZ,
    /// `Ctrl + Shift + E`.
    CtrlShiftE,
    /// `Ctrl + Alt + E` / `Ctrl + Option + E`.
    CtrlAltE,
}

impl ToggleHotkey {
    /// Parse a serialized hotkey string (case-insensitive) from `config.json`.
    pub fn from_config_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "alt+z" | "opt+z" => Self::AltZ,
            "ctrl+shift+z" => Self::CtrlShiftZ,
            "ctrl+shift+e" => Self::CtrlShiftE,
            "ctrl+opt+e" | "ctrl+alt+e" => Self::CtrlAltE,
            "ctrl+shift" => Self::CtrlShift,
            _ => Self::CtrlShift,
        }
    }

    /// Canonical config string representation.
    pub fn as_config_str(self) -> &'static str {
        match self {
            Self::AltZ => "alt+z",
            Self::CtrlShiftZ => "ctrl+shift+z",
            Self::CtrlShiftE => "ctrl+shift+e",
            Self::CtrlAltE => "ctrl+alt+e",
            Self::CtrlShift => "ctrl+shift",
        }
    }

    /// Human-readable label shown in tray menus and tooltips.
    pub fn label(self) -> &'static str {
        match self {
            Self::AltZ => "Alt+Z",
            Self::CtrlShiftZ => "Ctrl+Shift+Z",
            Self::CtrlShiftE => "Ctrl+Shift+E",
            Self::CtrlAltE => "Ctrl+Alt+E",
            Self::CtrlShift => "Ctrl+Shift",
        }
    }

    /// Check whether a key-down event with `(ctrl, alt, shift, ascii_lower)` triggers this hotkey.
    ///
    /// Note: `AltZ` also accepts `Ctrl+Shift+Z` as a safe secondary shortcut on Windows/Linux
    /// so existing users never lose muscle memory.
    pub fn matches_key(self, ctrl: bool, alt: bool, shift: bool, ascii_lower: u8) -> bool {
        match self {
            Self::AltZ => {
                (alt && !ctrl && !shift && ascii_lower == b'z')
                    || (ctrl && shift && !alt && ascii_lower == b'z')
            }
            Self::CtrlShiftZ => ctrl && shift && !alt && ascii_lower == b'z',
            Self::CtrlShiftE => ctrl && shift && !alt && ascii_lower == b'e',
            Self::CtrlAltE => ctrl && alt && !shift && ascii_lower == b'e',
            Self::CtrlShift => false,
        }
    }
}

/// Generate a non-static per-process synthetic event nonce (`!= 0`) to tag EnVi's own injected keys.
///
/// Mixes process ID, current timestamp nanoseconds, and stack address entropy via SplitMix64
/// so external processes cannot trivially spoof a hardcoded static constant.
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
    // Keep non-zero and fit cleanly inside positive signed 64-bit / 32-bit platforms.
    let masked = z & 0x7FFF_FFFF;
    if masked == 0 {
        0x4556_0001
    } else {
        masked
    }
}

/// Unambiguous browser window-title markers for web remote-desktop apps only.
/// Intentionally excludes generic words (`remote desktop`, `workspaces`, `anydesk`, etc.)
/// that appear in Google Search, Google Workspace, Notion, Slack, or chat pages.
pub const REMOTE_TITLE_MARKERS: &[&str] = &[
    "chrome remote desktop",
    "remotedesktop.google.com",
    "máy tính từ xa của chrome",
];

/// Return `true` if a browser window title matches an unambiguous remote desktop web app title.
pub fn title_is_remote_session(title: &str) -> bool {
    let lower = title.to_lowercase();
    REMOTE_TITLE_MARKERS.iter().any(|m| lower.contains(m))
}

/// Exact remote-desktop web hostnames (hostname-only check, never matches search queries or paths).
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

/// Suffixes of dedicated web remote-desktop services (matched strictly on URL hostname).
const REMOTE_WEB_HOST_SUFFIXES: &[&str] = &[".kasmweb.com", ".meshcentral.com", ".splashtop.com"];

/// Return `true` ONLY when `raw_url` has a hostname belonging to a dedicated web remote-desktop
/// service. Never false-positives on Google Search, Google Workspace, GitHub, or chat messages.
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

/// Return `true` if a browser window title is too generic to remember as a remote host title.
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

/// Bounded session-title memory for connected remote desktop browser tabs (e.g. `MacBook`, `B660M`).
#[derive(Debug, Default, Clone)]
pub struct RemoteTabMemory {
    known_titles: BTreeSet<String>,
}

impl RemoteTabMemory {
    /// Maximum number of distinct remote host titles remembered per session.
    pub const MAX_TITLES: usize = 32;

    /// Create an empty remote tab title tracker.
    pub fn new() -> Self {
        Self::default()
    }

    /// Remember a non-generic remote host tab title (bounded to `MAX_TITLES`).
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

    /// Check whether `title` is either a direct remote marker or a previously remembered host title.
    pub fn is_remote(&self, title: &str) -> bool {
        let trimmed = title.trim();
        title_is_remote_session(trimmed) || self.known_titles.contains(trimmed)
    }
}

/// Load `EnViRuntimeConfig` from `config_path`, automatically falling back to `config.json.bak`
/// if the primary file is missing, empty, or corrupted.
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

pub fn load_config_with_backup(config_path: &Path) -> EnViRuntimeConfig {
    let mut candidates = vec![config_path.to_path_buf()];
    let mut bak = config_path.as_os_str().to_os_string();
    bak.push(".bak");
    candidates.push(std::path::PathBuf::from(bak));

    for path in candidates {
        // Cấu hình thật chỉ vài KB: tệp quá 1 MB là hỏng hoặc bị phá, không đọc vào bộ nhớ.
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1_048_576) {
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(&path) {
            let trimmed = raw.trim_start_matches('\u{feff}').trim();
            if trimmed.starts_with('{') && trimmed.ends_with('}') {
                return parse_config_json(trimmed);
            }
        }
    }
    EnViRuntimeConfig::default()
}

/// Parse an EnVi `config.json` document into `EnViRuntimeConfig` using a string-aware RFC-8259 scanner.
pub fn parse_config_json(raw: &str) -> EnViRuntimeConfig {
    let mut out = EnViRuntimeConfig::default();
    if let Some(sv) = parse_json_int(raw, "schemaVersion") {
        if sv > 0 {
            out.schema_version = sv as u32;
        }
    }
    if let Some(en) = parse_json_bool(raw, "vietnameseEnabled") {
        out.vietnamese_enabled = en;
    }
    if let Some(m) = parse_json_int(raw, "method") {
        out.engine.method = match m {
            1 => InputMethod::Vni,
            2 => InputMethod::Viqr,
            _ => InputMethod::Telex,
        };
    }
    if let Some(t) = parse_json_int(raw, "modernTone") {
        out.engine.tone_placement = if t == 0 {
            TonePlacement::Classic
        } else {
            TonePlacement::Modern
        };
    }
    if let Some(sr) = parse_json_bool(raw, "smartRestore") {
        out.engine.smart_restore = sr;
    }
    if let Some(ac) = parse_json_bool(raw, "autoCorrect") {
        out.engine.auto_correct = ac;
    }
    if let Some(on) = parse_json_bool(raw, "autoCapitalize") {
        out.engine.auto_capitalize = on;
    }
    if let Some(on) = parse_json_bool(raw, "quickTyping") {
        out.engine.quick_typing = on;
    }
    if let Some(rm) = parse_json_int(raw, "remoteMode") {
        out.engine.remote_policy = if rm == 1 {
            RemoteCommitPolicy::LocalSafeCommit
        } else {
            RemoteCommitPolicy::PassThroughToRemote
        };
    }
    if let Some(wu) = parse_json_bool(raw, "wStandaloneUHorn") {
        out.engine.w_standalone_u_horn = wu;
    }
    if let Some(me) = parse_json_bool(raw, "macroEnabled") {
        out.macro_enabled = me;
    }
    if let Some(au) = parse_json_bool(raw, "autoUpdate") {
        out.auto_update = au;
    }
    if let Some(on) = parse_json_bool(raw, "quitRivals") {
        out.quit_rivals = on;
    }
    if let Some(fa) = parse_json_bool(raw, "fixAutocomplete") {
        out.fix_autocomplete = fa;
    }
    if let Some(hk) = parse_json_string(raw, "toggleHotkey") {
        out.toggle_hotkey = ToggleHotkey::from_config_str(&hk);
    }
    // Always load macros (even when disabled) so saving settings never wipes the user's list;
    // callers decide whether to apply them based on `macro_enabled`.
    out.macros = parse_json_string_map(raw, "macros");
    out.bypass_apps = parse_json_string_array(raw, "bypassApps");
    out.remote_hosts = parse_json_string_array(raw, "remoteHosts");
    out.sealed = parse_json_string(raw, "sealed").unwrap_or_default();
    out
}

/// Keys owned by `EnViRuntimeConfig`; any other top-level key in `config.json` is preserved verbatim.
const KNOWN_CONFIG_KEYS: &[&str] = &[
    "schemaVersion",
    "vietnameseEnabled",
    "method",
    "modernTone",
    "smartRestore",
    "autoCorrect",
    "autoCapitalize",
    "quickTyping",
    "macroEnabled",
    "autoUpdate",
    "fixAutocomplete",
    "quitRivals",
    "remoteMode",
    "wStandaloneUHorn",
    "toggleHotkey",
    "macros",
    "bypassApps",
    "remoteHosts",
    "sealed",
];

/// Escape a string as a complete RFC-8259 JSON string literal (including surrounding quotes).
pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Return the end index (exclusive) of the JSON value starting at `start`, or `None` if malformed.
fn json_value_end(raw: &str, start: usize) -> Option<usize> {
    let bytes = raw.as_bytes();
    let mut i = start;
    let mut depth = 0i32;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                let (_, next) = parse_json_quoted(raw, i)?;
                i = next;
                if depth == 0 {
                    return Some(i);
                }
                continue;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                if depth == 0 {
                    return Some(i);
                }
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            b',' if depth == 0 => return Some(i),
            _ => {}
        }
        i += 1;
    }
    if depth == 0 {
        Some(i)
    } else {
        None
    }
}

/// Extract top-level `(key, raw_value)` pairs from a JSON object, preserving raw value text.
/// Returns an empty list for malformed input (never panics).
pub fn top_level_entries(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let trimmed = raw.trim_start_matches('\u{feff}');
    let bytes = trimmed.as_bytes();
    let Some(mut i) = trimmed.find('{').map(|p| p + 1) else {
        return out;
    };
    loop {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'"' {
            return out;
        }
        let Some((key, next)) = parse_json_quoted(trimmed, i) else {
            return out;
        };
        i = next;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if bytes.get(i) != Some(&b':') {
            return out;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let Some(end) = json_value_end(trimmed, i) else {
            return out;
        };
        let Some(val) = trimmed.get(i..end) else {
            return out;
        };
        let val = val.trim();
        if val.is_empty() {
            return out;
        }
        out.push((key, val.to_owned()));
        i = end;
    }
}

/// Serialize `cfg` to pretty JSON, preserving any unknown top-level keys from `existing_raw`.
pub fn serialize_config(cfg: &EnViRuntimeConfig, existing_raw: Option<&str>) -> String {
    let method_i = match cfg.engine.method {
        InputMethod::Vni => 1,
        InputMethod::Viqr => 2,
        _ => 0,
    };
    let tone_i = match cfg.engine.tone_placement {
        TonePlacement::Classic => 0,
        TonePlacement::Modern => 1,
    };
    let remote_i = match cfg.engine.remote_policy {
        RemoteCommitPolicy::LocalSafeCommit => 1,
        RemoteCommitPolicy::PassThroughToRemote => 0,
    };
    let list = |items: &[String]| -> String {
        let parts: Vec<String> = items.iter().map(|s| json_escape(s)).collect();
        format!("[{}]", parts.join(", "))
    };
    let macros: Vec<String> = cfg
        .macros
        .iter()
        .map(|(k, v)| format!("{}: {}", json_escape(k), json_escape(v)))
        .collect();
    let mut entries: Vec<(String, String)> = vec![
        (
            "schemaVersion".into(),
            cfg.schema_version.max(1).to_string(),
        ),
        (
            "vietnameseEnabled".into(),
            cfg.vietnamese_enabled.to_string(),
        ),
        ("method".into(), method_i.to_string()),
        ("modernTone".into(), tone_i.to_string()),
        ("smartRestore".into(), cfg.engine.smart_restore.to_string()),
        ("autoCorrect".into(), cfg.engine.auto_correct.to_string()),
        (
            "autoCapitalize".into(),
            cfg.engine.auto_capitalize.to_string(),
        ),
        ("quickTyping".into(), cfg.engine.quick_typing.to_string()),
        ("macroEnabled".into(), cfg.macro_enabled.to_string()),
        ("autoUpdate".into(), cfg.auto_update.to_string()),
        ("fixAutocomplete".into(), cfg.fix_autocomplete.to_string()),
        ("quitRivals".into(), cfg.quit_rivals.to_string()),
        ("remoteMode".into(), remote_i.to_string()),
        (
            "wStandaloneUHorn".into(),
            cfg.engine.w_standalone_u_horn.to_string(),
        ),
        (
            "toggleHotkey".into(),
            json_escape(cfg.toggle_hotkey.as_config_str()),
        ),
        ("macros".into(), format!("{{{}}}", macros.join(", "))),
        ("bypassApps".into(), list(&cfg.bypass_apps)),
        ("remoteHosts".into(), list(&cfg.remote_hosts)),
    ];
    if !cfg.sealed.is_empty() {
        entries.push(("sealed".into(), json_escape(&cfg.sealed)));
    }
    if let Some(raw) = existing_raw {
        for (k, v) in top_level_entries(raw) {
            if !KNOWN_CONFIG_KEYS.contains(&k.as_str()) && !entries.iter().any(|(ek, _)| *ek == k) {
                entries.push((k, v));
            }
        }
    }
    let body: Vec<String> = entries
        .iter()
        .map(|(k, v)| format!("  {}: {}", json_escape(k), v))
        .collect();
    format!("{{\n{}\n}}\n", body.join(",\n"))
}

/// Atomically save `cfg` to `path`: keep an atomic `.bak` of the previous file, write to a
/// unique per-PID/sequence `.tmp` file (prevents cross-thread/cross-process `.tmp` collisions),
/// flush to disk, and rename with transient-lock retry for Windows antivirus/concurrent reads.
pub fn save_config_atomic(path: &Path, cfg: &EnViRuntimeConfig) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let existing = std::fs::read_to_string(path).ok();
    let json = serialize_config(cfg, existing.as_deref());
    let pid = std::process::id();
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);

    if let Some(prev) = existing.as_deref() {
        if prev.trim_start_matches('\u{feff}').trim().starts_with('{') {
            let mut bak = path.as_os_str().to_os_string();
            bak.push(".bak");
            let bak = std::path::PathBuf::from(bak);
            let mut bak_tmp = path.as_os_str().to_os_string();
            bak_tmp.push(format!(".{pid}.{seq}.bak.tmp"));
            let bak_tmp = std::path::PathBuf::from(bak_tmp);
            if let Ok(mut bf) = std::fs::File::create(&bak_tmp) {
                if bf.write_all(prev.as_bytes()).is_ok() && bf.sync_all().is_ok() {
                    drop(bf);
                    let _ = std::fs::rename(&bak_tmp, &bak);
                } else {
                    drop(bf);
                    let _ = std::fs::remove_file(&bak_tmp);
                }
            }
        }
    }

    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(format!(".{pid}.{seq}.tmp"));
    let tmp = std::path::PathBuf::from(tmp);
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(json.as_bytes())?;
        f.sync_all()?;
    }
    let mut last_err = None;
    for attempt in 0..4 {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                if attempt < 3 {
                    std::thread::sleep(std::time::Duration::from_millis(12));
                }
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(last_err.unwrap_or_else(|| std::io::Error::other("rename failed")))
}

/// Parse a strict `vX.Y.Z` / `X.Y.Z` release tag (rejects anything else, so tags are safe to embed
/// in download URLs / scripts).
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

/// `true` if release `remote` (e.g. `v1.0.12`) is strictly newer than `local` (e.g. `1.0.11`).
pub fn is_newer_version(remote: &str, local: &str) -> bool {
    match (parse_semver_tag(remote), parse_semver_tag(local)) {
        (Some(r), Some(l)) => r > l,
        _ => false,
    }
}

/// Parse a multi-line `abbreviation = replacement` text box into a macro map.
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

/// Format a macro map as `abbreviation = replacement` lines joined by `\r\n` (Win32 edit control).
pub fn format_macro_lines(macros: &BTreeMap<String, String>) -> String {
    macros
        .iter()
        .map(|(k, v)| format!("{k} = {}", one_line(v)))
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Parse a multi-line list text box: trims, drops empty lines and case-insensitive duplicates.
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

/// Browser window-title suffixes stripped to recover the page (host) title.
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

/// Strip a trailing ` - Google Chrome` style browser suffix (and Edge's ` and N more pages`).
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

/// Return `true` if the browser `title` (minus browser suffix) exactly equals a declared remote host
/// (case-insensitive). Exact match avoids false positives like host `Mac` vs page `Macros`.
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

/// Find the value slice immediately following a top-level JSON key `"key":` while skipping string literals.
fn find_json_value<'a>(raw: &'a str, key: &str) -> Option<&'a str> {
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    let mut depth = 0i32;
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                i += 1;
            }
            b'"' => {
                let (s, next) = parse_json_quoted(raw, i)?;
                i = next;
                if depth == 1 && s == key {
                    let rest = raw.get(i..)?.trim_start();
                    if let Some(after_colon) = rest.strip_prefix(':') {
                        return Some(after_colon.trim_start());
                    }
                }
            }
            _ => i += 1,
        }
    }
    None
}

/// Decode a JSON quoted string starting at `start` (must point to `"`), handling `\"`, `\\`, `\n`, `\t`, and `\uXXXX` (including surrogate pairs).
fn parse_json_quoted(raw: &str, start: usize) -> Option<(String, usize)> {
    let bytes = raw.as_bytes();
    if *bytes.get(start)? != b'"' {
        return None;
    }
    let mut i = start + 1;
    let mut out = String::new();
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            return Some((out, i + 1));
        }
        if b == b'\\' {
            i += 1;
            let esc = *bytes.get(i)?;
            match esc {
                b'"' => {
                    out.push('"');
                    i += 1;
                }
                b'\\' => {
                    out.push('\\');
                    i += 1;
                }
                b'/' => {
                    out.push('/');
                    i += 1;
                }
                b'n' => {
                    out.push('\n');
                    i += 1;
                }
                b'r' => {
                    out.push('\r');
                    i += 1;
                }
                b't' => {
                    out.push('\t');
                    i += 1;
                }
                b'u' => {
                    let hex = raw.get(i + 1..i + 5)?;
                    let unit1 = u16::from_str_radix(hex, 16).ok()?;
                    i += 5;
                    if (0xD800..=0xDBFF).contains(&unit1) {
                        if raw.get(i..i + 2) == Some("\\u") {
                            if let Some(hex2) = raw.get(i + 2..i + 6) {
                                if let Ok(unit2) = u16::from_str_radix(hex2, 16) {
                                    if (0xDC00..=0xDFFF).contains(&unit2) {
                                        let cp = 0x10000
                                            + ((u32::from(unit1) - 0xD800) << 10)
                                            + (u32::from(unit2) - 0xDC00);
                                        if let Some(c) = char::from_u32(cp) {
                                            out.push(c);
                                        }
                                        i += 6;
                                        continue;
                                    }
                                }
                            }
                        }
                    } else if let Some(c) = char::from_u32(u32::from(unit1)) {
                        out.push(c);
                    }
                }
                _ => {
                    out.push(esc as char);
                    i += 1;
                }
            }
        } else {
            let ch = raw.get(i..)?.chars().next()?;
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    None
}

/// Extract a top-level boolean field from JSON.
pub fn parse_json_bool(raw: &str, key: &str) -> Option<bool> {
    let v = find_json_value(raw, key)?;
    if v.starts_with("true") {
        Some(true)
    } else if v.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

/// Extract a top-level integer field from JSON.
pub fn parse_json_int(raw: &str, key: &str) -> Option<i64> {
    let v = find_json_value(raw, key)?;
    let num: String = v
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    num.parse().ok()
}

/// Extract a top-level string field from JSON.
pub fn parse_json_string(raw: &str, key: &str) -> Option<String> {
    let v = find_json_value(raw, key)?;
    parse_json_quoted(v, 0).map(|(s, _)| s)
}

/// Extract a top-level `string -> string` object (e.g. `macros`) from JSON.
pub fn parse_json_string_map(raw: &str, key: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Some(v) = find_json_value(raw, key) else {
        return map;
    };
    if !v.starts_with('{') {
        return map;
    }
    let bytes = v.as_bytes();
    let mut i = 1usize;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'}' {
            break;
        }
        let Some((k, next_i)) = parse_json_quoted(v, i) else {
            break;
        };
        i = next_i;
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b':') {
            i += 1;
        }
        let Some((val, next_v)) = parse_json_quoted(v, i) else {
            break;
        };
        i = next_v;
        if !k.trim().is_empty() {
            map.insert(k, val);
        }
    }
    map
}

/// Extract a top-level `string[]` array (e.g. `bypassApps`) from JSON.
pub fn parse_json_string_array(raw: &str, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Some(v) = find_json_value(raw, key) else {
        return out;
    };
    if !v.starts_with('[') {
        return out;
    }
    let bytes = v.as_bytes();
    let mut i = 1usize;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b']' {
            break;
        }
        let Some((item, next_i)) = parse_json_quoted(v, i) else {
            break;
        };
        i = next_i;
        if !item.trim().is_empty() {
            out.push(item);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_engine_setting_in_the_file_reaches_the_engine() {
        let rt = parse_config_json(
            r#"{"method":1,"modernTone":0,"smartRestore":false,"autoCorrect":false,"autoCapitalize":true,"quickTyping":true,"remoteMode":1,"wStandaloneUHorn":false}"#,
        );
        let mut cfg = LayoutConfig::default();
        rt.apply_engine_settings(&mut cfg);
        assert_eq!(cfg.method, InputMethod::Vni);
        assert_eq!(cfg.tone_placement, TonePlacement::Classic);
        assert_eq!(cfg.remote_policy, RemoteCommitPolicy::LocalSafeCommit);
        assert!(cfg.auto_capitalize && cfg.quick_typing);
        assert!(!cfg.smart_restore && !cfg.auto_correct && !cfg.w_standalone_u_horn);
    }

    #[test]
    fn parses_unicode_escapes_and_surrogates_in_macros() {
        let json = r#"{
            "vietnameseEnabled": true,
            "method": 1,
            "modernTone": 0,
            "smartRestore": true,
            "autoCorrect": false,
            "remoteMode": 1,
            "macroEnabled": true,
            "autoUpdate": false,
            "toggleHotkey": "ctrl+shift+e",
            "macros": {
                "vn": "Vi\u1ec7t Nam \uD83D\uDD25",
                "q": "A \"quoted\" \\path"
            },
            "bypassApps": ["code.exe", "wt.exe"]
        }"#;
        let cfg = parse_config_json(json);
        assert!(cfg.vietnamese_enabled);
        assert_eq!(cfg.engine.method, InputMethod::Vni);
        assert_eq!(cfg.engine.tone_placement, TonePlacement::Classic);
        assert!(!cfg.engine.auto_correct);
        assert_eq!(
            cfg.engine.remote_policy,
            RemoteCommitPolicy::LocalSafeCommit
        );
        assert!(!cfg.auto_update);
        assert_eq!(cfg.toggle_hotkey, ToggleHotkey::CtrlShiftE);
        assert_eq!(
            cfg.macros.get("vn").map(String::as_str),
            Some("Việt Nam 🔥")
        );
        assert_eq!(
            cfg.macros.get("q").map(String::as_str),
            Some("A \"quoted\" \\path")
        );
        assert_eq!(cfg.bypass_apps, vec!["code.exe", "wt.exe"]);
    }

    #[test]
    fn hotkey_matching_covers_all_presets() {
        assert!(ToggleHotkey::AltZ.matches_key(false, true, false, b'z'));
        assert!(ToggleHotkey::AltZ.matches_key(true, false, true, b'z'));
        assert!(!ToggleHotkey::AltZ.matches_key(true, true, false, b'z'));
        assert!(ToggleHotkey::CtrlShiftE.matches_key(true, false, true, b'e'));
        assert!(ToggleHotkey::CtrlAltE.matches_key(true, true, false, b'e'));
        assert!(!ToggleHotkey::CtrlShift.matches_key(true, false, true, b'e'));
    }

    #[test]
    fn remote_tab_memory_ignores_generic_and_remembers_hosts() {
        let mut mem = RemoteTabMemory::new();
        assert!(mem.is_remote("Chrome Remote Desktop - MacBook"));
        mem.remember("Google Chrome");
        assert!(!mem.is_remote("Google Chrome"));
        mem.remember("B660M");
        assert!(mem.is_remote("B660M"));
    }

    #[test]
    fn disabled_macros_are_still_loaded_and_never_wiped_on_save() {
        let json = r#"{"macroEnabled": false, "macros": {"vn": "Việt Nam"}}"#;
        let cfg = parse_config_json(json);
        assert!(!cfg.macro_enabled);
        assert_eq!(cfg.macros.get("vn").map(String::as_str), Some("Việt Nam"));
        let out = serialize_config(&cfg, Some(json));
        let back = parse_config_json(&out);
        assert_eq!(back.macros, cfg.macros);
        assert!(!back.macro_enabled);
    }

    #[test]
    fn serialize_round_trips_all_fields_and_preserves_unknown_keys() {
        let mut cfg = EnViRuntimeConfig {
            vietnamese_enabled: false,
            auto_update: false,
            toggle_hotkey: ToggleHotkey::CtrlShift,
            bypass_apps: vec!["code.exe".into()],
            remote_hosts: vec!["MacBook".into()],
            ..Default::default()
        };
        cfg.engine.method = InputMethod::Viqr;
        cfg.engine.tone_placement = TonePlacement::Classic;
        cfg.engine.remote_policy = RemoteCommitPolicy::LocalSafeCommit;
        cfg.macros
            .insert("q".into(), "a \"b\" \\ c\td\r\u{1}".into());
        let existing = r#"{"method": 0, "futureKey": {"a": [1, 2, "x,}"]}, "other": "s"}"#;
        let out = serialize_config(&cfg, Some(existing));
        let back = parse_config_json(&out);
        assert_eq!(back, cfg);
        let entries = top_level_entries(&out);
        assert!(entries
            .iter()
            .any(|(k, v)| k == "futureKey" && v == r#"{"a": [1, 2, "x,}"]}"#));
        assert!(entries.iter().any(|(k, v)| k == "other" && v == "\"s\""));
        assert_eq!(entries.iter().filter(|(k, _)| k == "method").count(), 1);
    }

    #[test]
    fn top_level_entries_never_panics_on_malformed_input() {
        for s in [
            "",
            "{",
            "{\"a\"",
            "{\"a\":",
            "{\"a\":[1,",
            "x",
            "{\"a\":1,\"b\"}",
        ] {
            let _ = top_level_entries(s);
        }
        assert_eq!(
            top_level_entries("{\"a\":1}"),
            vec![("a".into(), "1".into())]
        );
    }

    #[test]
    fn unknown_app_never_inherits_english_from_previous_app() {
        // App trước đang tắt tiếng Việt, app mới chưa được nhớ -> phải là tiếng Việt.
        assert!(vietnamese_for_app(None, true));
        assert!(!vietnamese_for_app(None, false));
        assert!(!vietnamese_for_app(Some(false), true));
        assert!(vietnamese_for_app(Some(true), false));
    }

    #[test]
    fn key_survives_when_nothing_was_injected() {
        // Gửi chữ thất bại hoàn toàn thì phím thật phải đi tiếp, gửi dở thì vẫn nuốt để khỏi đúp.
        assert!(!swallow_original_key(0));
        assert!(swallow_original_key(3));
    }

    #[test]
    fn hook_is_dead_only_when_input_outruns_it() {
        assert!(hook_looks_dead(10_000, 1_000));
        assert!(!hook_looks_dead(10_000, 9_500));
        assert!(!hook_looks_dead(1_000, 10_000));
        // Bộ đếm tick quay vòng sau 49 ngày.
        assert!(hook_looks_dead(5_000, u32::MAX - 100));
        assert!(!hook_looks_dead(100, u32::MAX - 100));
    }

    #[test]
    fn oversized_config_is_ignored() {
        // Tệp cấu hình phình bất thường không được đọc trọn vào bộ nhớ.
        let dir = std::env::temp_dir().join(format!("ev-big-{}", std::process::id()));
        std::fs::create_dir_all(&dir).ok();
        let path = dir.join("config.json");
        let big = format!(
            "{{\"vietnameseEnabled\":false,\"pad\":\"{}\"}}",
            "x".repeat(2_000_000)
        );
        assert!(std::fs::write(&path, big).is_ok());
        assert!(load_config_with_backup(&path).vietnamese_enabled);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn save_config_atomic_writes_backup_and_no_tmp_left() {
        let dir = std::env::temp_dir().join(format!("vnkey-cfg-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("config.json");
        std::fs::create_dir_all(&dir).ok();
        std::fs::write(&path, r#"{"keepMe": 7, "method": 1}"#).ok();
        let mut cfg = load_config_with_backup(&path);
        cfg.macros.insert("vn".into(), "Việt Nam".into());
        assert!(save_config_atomic(&path, &cfg).is_ok());
        let saved = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(saved.contains("\"keepMe\": 7"));
        assert_eq!(load_config_with_backup(&path), cfg);
        assert!(dir.join("config.json.bak").exists());
        assert!(!dir.join("config.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn macro_and_list_text_boxes_round_trip() {
        let m =
            parse_macro_lines("vn = Việt Nam\r\n  bad line\r\nhn=Hà Nội\r\n = x\r\na b = c\r\n");
        assert_eq!(m.len(), 2);
        assert_eq!(m.get("hn").map(String::as_str), Some("Hà Nội"));
        assert_eq!(parse_macro_lines(&format_macro_lines(&m)), m);
        assert_eq!(
            parse_list_lines(" code.exe \r\n\r\nCODE.EXE\r\nwt.exe"),
            vec!["code.exe", "wt.exe"]
        );
    }

    #[test]
    fn remote_host_matching_is_exact_after_stripping_browser_suffix() {
        let hosts = vec!["MacBook".to_owned(), "B660M".to_owned()];
        assert!(title_matches_remote_host("MacBook - Google Chrome", &hosts));
        assert!(title_matches_remote_host("b660m — Mozilla Firefox", &hosts));
        assert!(title_matches_remote_host("B660M", &hosts));
        assert!(!title_matches_remote_host(
            "MacBook Pro review - Google Chrome",
            &hosts
        ));
        assert!(!title_matches_remote_host("Gmail - Google Chrome", &hosts));
        assert!(!title_matches_remote_host("", &["".to_owned()]));
        assert_eq!(host_from_browser_title("A - B - Microsoft Edge"), "A - B");
        assert_eq!(ToggleHotkey::CtrlShift.label(), "Ctrl+Shift");
    }

    #[test]
    fn remote_url_and_title_never_false_positive_on_normal_websites() {
        assert!(url_is_remote_desktop(
            "https://remotedesktop.google.com/access/session/123"
        ));
        assert!(url_is_remote_desktop("remotedesktop.google.com/access"));
        assert!(url_is_remote_desktop("https://web.parsec.app/"));
        assert!(url_is_remote_desktop("https://my.anydesk.com/login"));
        assert!(url_is_remote_desktop("https://box.meshcentral.com:443/"));
        // Normal websites, Google Search, Google Workspace, Notion, ChatGPT MUST return false
        assert!(!url_is_remote_desktop("https://workspace.google.com/"));
        assert!(!url_is_remote_desktop(
            "https://www.google.com/search?q=remotedesktop.google.com"
        ));
        assert!(!url_is_remote_desktop(
            "https://www.google.com/search?q=anydesk+download"
        ));
        assert!(!url_is_remote_desktop("https://chatgpt.com/c/123"));
        assert!(!url_is_remote_desktop("remote desktop tutorial"));
        assert!(title_is_remote_session(
            "Chrome Remote Desktop - Google Chrome"
        ));
        assert!(!title_is_remote_session(
            "How to use remote desktop - Google Search - Google Chrome"
        ));
        assert!(!title_is_remote_session("Google Workspace - Google Chrome"));
    }

    #[test]
    fn semver_tags_are_strict_and_compare_numerically() {
        assert_eq!(parse_semver_tag("v1.0.12"), Some((1, 0, 12)));
        assert_eq!(parse_semver_tag("2.3.4"), Some((2, 3, 4)));
        for bad in [
            "",
            "v1.0",
            "v1.0.0.1",
            "v1.0.x",
            "v1..2",
            "v1.0.1;rm",
            "v-1.0.0",
            "v1.0.1234567",
        ] {
            assert_eq!(parse_semver_tag(bad), None, "{bad}");
        }
        assert!(is_newer_version("v1.0.12", "1.0.11"));
        assert!(is_newer_version("v1.1.0", "1.0.99"));
        assert!(!is_newer_version("v1.0.11", "1.0.11"));
        assert!(!is_newer_version("v1.0.9", "1.0.10"));
        assert!(!is_newer_version("garbage", "1.0.0"));
    }

    #[test]
    fn json_escape_handles_control_characters() {
        assert_eq!(json_escape("a\u{1}b"), "\"a\\u0001b\"");
        assert_eq!(json_escape("\r\n\t"), "\"\\r\\n\\t\"");
    }

    #[test]
    fn synthetic_nonce_is_nonzero_and_fits_31_bits() {
        let n = generate_synthetic_nonce();
        assert_ne!(n, 0);
        assert!(n <= 0x7FFF_FFFF);
    }

    #[test]
    fn fuzz_malformed_json_never_panics() {
        let adversarial = [
            "",
            "{",
            "{\"macros\":{\"a\":\"\\uD83D",
            "{\"macros\":{\"a\":\"\\uZZZZ\"}}",
            "{\"bypassApps\":[\"a\",\"b\\\"",
            "{\"method\":99999999999999999999999}",
            "{\"schemaVersion\":-5,\"vietnameseEnabled\":null}",
            "\"\"\"\"\"{{{{{[[[[[\\\\\\\\\\",
        ];
        for sample in adversarial {
            let _ = parse_config_json(sample);
        }
        // Deterministic PRNG byte-slicing fuzz across 256 truncated prefixes of a rich config
        let rich = r#"{"schemaVersion":2,"vietnameseEnabled":true,"method":1,"macros":{"vn":"Vi\u1ec7t Nam \uD83D\uDD25"},"bypassApps":["code.exe"]}"#;
        for cut in 0..=rich.len() {
            if rich.is_char_boundary(cut) {
                let _ = parse_config_json(&rich[..cut]);
            }
        }
    }

    #[test]
    fn typing_options_survive_a_save_and_default_to_off() {
        let on = parse_config_json(r#"{"autoCapitalize": true, "quickTyping": true}"#);
        let saved = parse_config_json(&serialize_config(&on, None));
        assert!(saved.engine.auto_capitalize && saved.engine.quick_typing);
        let off = parse_config_json("{}");
        assert!(!off.engine.auto_capitalize && !off.engine.quick_typing);
    }
}
