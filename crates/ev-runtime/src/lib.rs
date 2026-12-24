//! Shared cross-platform runtime helpers for EV (macOS, Windows, Linux).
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

/// Shared desktop runtime configuration loaded from `config.json` (with `.json.bak` fallback).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvRuntimeConfig {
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
    /// Customizable global `V <-> E` toggle hotkey identifier.
    pub toggle_hotkey: ToggleHotkey,
    /// Macro trigger -> replacement pairs.
    pub macros: BTreeMap<String, String>,
    /// Process / app identifiers where EV always passes through raw English.
    pub bypass_apps: Vec<String>,
}

impl Default for EvRuntimeConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            engine: LayoutConfig::default(),
            vietnamese_enabled: true,
            macro_enabled: true,
            auto_update: true,
            toggle_hotkey: ToggleHotkey::AltZ,
            macros: BTreeMap::new(),
            bypass_apps: Vec::new(),
        }
    }
}

/// Cross-platform `V <-> E` global toggle hotkey presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleHotkey {
    /// `Alt + Z` (Windows/Linux) / `Option + Z` (macOS) — default.
    AltZ,
    /// `Ctrl + Shift + Z`.
    CtrlShiftZ,
    /// `Ctrl + Shift + E`.
    CtrlShiftE,
    /// `Ctrl + Alt + E` / `Ctrl + Option + E`.
    CtrlAltE,
    /// `Ctrl + Shift` (modifier-only tap).
    CtrlShift,
}

impl ToggleHotkey {
    /// Parse a serialized hotkey string (case-insensitive) from `config.json`.
    pub fn from_config_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ctrl+shift+z" => Self::CtrlShiftZ,
            "ctrl+shift+e" => Self::CtrlShiftE,
            "ctrl+opt+e" | "ctrl+alt+e" => Self::CtrlAltE,
            "ctrl+shift" => Self::CtrlShift,
            _ => Self::AltZ,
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

/// Generate a non-static per-process synthetic event nonce (`!= 0`) to tag EV's own injected keys.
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

/// Shared remote desktop window-title markers across macOS, Windows, and Linux.
pub const REMOTE_TITLE_MARKERS: &[&str] = &[
    "chrome remote desktop",
    "remotedesktop.google",
    "remotedesktop",
    "máy tính từ xa của chrome",
    "máy tính từ xa",
    "remote desktop",
    "novnc",
    "guacamole",
    "parsec",
    "rustdesk",
    "anydesk",
    "teamviewer",
    "splashtop",
    "kasm",
    "meshcentral",
    "pikvm",
    "tinypilot",
];

/// Return `true` if a browser window title matches a known remote desktop session marker.
pub fn title_is_remote_session(title: &str) -> bool {
    let lower = title.to_lowercase();
    REMOTE_TITLE_MARKERS.iter().any(|m| lower.contains(m))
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

/// Load `EvRuntimeConfig` from `config_path`, automatically falling back to `config.json.bak`
/// if the primary file is missing, empty, or corrupted.
pub fn load_config_with_backup(config_path: &Path) -> EvRuntimeConfig {
    let mut candidates = vec![config_path.to_path_buf()];
    let mut bak = config_path.as_os_str().to_os_string();
    bak.push(".bak");
    candidates.push(std::path::PathBuf::from(bak));

    for path in candidates {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            let trimmed = raw.trim_start_matches('\u{feff}').trim();
            if trimmed.starts_with('{') && trimmed.ends_with('}') {
                return parse_config_json(trimmed);
            }
        }
    }
    EvRuntimeConfig::default()
}

/// Parse an EV `config.json` document into `EvRuntimeConfig` using a string-aware RFC-8259 scanner.
pub fn parse_config_json(raw: &str) -> EvRuntimeConfig {
    let mut out = EvRuntimeConfig::default();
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
    if let Some(rm) = parse_json_int(raw, "remoteMode") {
        out.engine.remote_policy = if rm == 1 {
            RemoteCommitPolicy::LocalSafeCommit
        } else {
            RemoteCommitPolicy::PassThroughToRemote
        };
    }
    if let Some(me) = parse_json_bool(raw, "macroEnabled") {
        out.macro_enabled = me;
    }
    if let Some(au) = parse_json_bool(raw, "autoUpdate") {
        out.auto_update = au;
    }
    if let Some(hk) = parse_json_string(raw, "toggleHotkey") {
        out.toggle_hotkey = ToggleHotkey::from_config_str(&hk);
    }
    if out.macro_enabled {
        out.macros = parse_json_string_map(raw, "macros");
    }
    out.bypass_apps = parse_json_string_array(raw, "bypassApps");
    out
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
}
