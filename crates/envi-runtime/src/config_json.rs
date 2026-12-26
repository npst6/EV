// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Đọc, ghi nguyên tử và phân tích tệp cấu hình `config.json` theo chuẩn RFC-8259.

use std::collections::BTreeMap;
use std::path::Path;

use ime_protocol::{InputMethod, RemoteCommitPolicy, TonePlacement};

use crate::{Appearance, EnViRuntimeConfig, ToggleHotkey, UiLanguage};

/// Kiểm tra đường dẫn là tệp thường (từ chối symlink/FIFO để tránh treo đọc `/dev/zero` hoặc tráo tệp).
fn is_safe_regular_file(path: &Path, max_bytes: u64) -> bool {
    std::fs::symlink_metadata(path)
        .is_ok_and(|meta| meta.file_type().is_file() && meta.len() <= max_bytes)
}

/// Kiểm tra chuỗi JSON là đối tượng hợp lệ tối thiểu: `{}` hoặc có ít nhất một cặp khóa-giá trị cấp 1.
/// Nhờ vậy tệp hỏng dạng `{ broken }` sẽ không được tin và sẽ rơi về `.bak`, đồng thời không đè `.bak`.
fn is_valid_config_object(raw: &str) -> bool {
    let trimmed = raw.trim_start_matches('\u{feff}').trim();
    if !(trimmed.starts_with('{') && trimmed.ends_with('}')) {
        return false;
    }
    let inner = trimmed
        .get(1..trimmed.len().saturating_sub(1))
        .map(str::trim)
        .unwrap_or("");
    inner.is_empty() || !top_level_entries(trimmed).is_empty()
}

/// Tạo tệp tạm mới độc quyền (`create_new(true)`, quyền `0600` trên Unix) để chống tấn công symlink
/// và không tạo khe hở quyền `0644 -> 0600` khi ghi danh sách gõ tắt.
fn create_private_new_file(path: &Path) -> std::io::Result<std::fs::File> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
}

pub fn load_config_with_backup(config_path: &Path) -> EnViRuntimeConfig {
    let mut candidates = vec![config_path.to_path_buf()];
    let mut bak = config_path.as_os_str().to_os_string();
    bak.push(".bak");
    candidates.push(std::path::PathBuf::from(bak));

    for path in candidates {
        // Cấu hình thật chỉ vài KB: từ chối symlink/FIFO và tệp quá 1 MB trước khi đọc vào RAM.
        if !is_safe_regular_file(&path, 1_048_576) {
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(&path) {
            let trimmed = raw.trim_start_matches('\u{feff}').trim();
            if is_valid_config_object(trimmed) {
                return parse_config_json(trimmed);
            }
        }
    }
    EnViRuntimeConfig::default()
}

/// Phân tích chuỗi JSON `config.json` của EnVi sang `EnViRuntimeConfig` bằng bộ quét RFC-8259.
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
    if let Some(on) = parse_json_bool(raw, "escRestoreRaw") {
        out.engine.esc_restore_raw = on;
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
    if let Some(lang) = parse_json_string(raw, "uiLanguage") {
        out.ui_language = UiLanguage::from_config_str(&lang);
    }
    if let Some(mode) = parse_json_int(raw, "appearanceMode") {
        out.appearance = Appearance::from_config_int(mode);
    }
    if let Some(on) = parse_json_bool(raw, "macroInEnglish") {
        out.macro_in_english = on;
    }
    if let Some(on) = parse_json_bool(raw, "toggleSound") {
        out.toggle_sound = on;
    }
    if let Some(on) = parse_json_bool(raw, "launchAtLogin") {
        out.launch_at_login = on;
    }
    if let Some(hk) = parse_json_string(raw, "toggleHotkey") {
        out.toggle_hotkey = ToggleHotkey::from_config_str(&hk);
    }
    // Luôn nạp danh sách gõ tắt kể cả khi đang tắt, để lưu cài đặt không làm mất từ của người dùng.
    out.macros = parse_json_string_map(raw, "macros");
    out.bypass_apps = parse_json_string_array(raw, "bypassApps");
    out.remote_hosts = parse_json_string_array(raw, "remoteHosts");
    out.sealed = parse_json_string(raw, "sealed").unwrap_or_default();
    out
}

/// Các khóa thuộc sở hữu của `EnViRuntimeConfig`; mọi khóa cấp cao khác trong `config.json` được giữ nguyên.
const KNOWN_CONFIG_KEYS: &[&str] = &[
    "schemaVersion",
    "vietnameseEnabled",
    "method",
    "modernTone",
    "smartRestore",
    "autoCorrect",
    "autoCapitalize",
    "quickTyping",
    "escRestoreRaw",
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
    "uiLanguage",
    "appearanceMode",
    "macroInEnglish",
    "toggleSound",
    "launchAtLogin",
    "sealed",
];

/// Thoát ký tự đặc biệt thành chuỗi JSON hợp lệ theo RFC-8259 (kèm dấu ngoặc kép hai đầu).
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

/// Trả về chỉ số kết thúc (không bao gồm) của giá trị JSON bắt đầu tại `start`, hoặc `None` nếu lỗi cú pháp.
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

/// Trích xuất các cặp `(key, raw_value)` ở cấp ngoài cùng của đối tượng JSON, giữ nguyên giá trị thô.
/// Trả về danh sách rỗng nếu JSON lỗi (không bao giờ panic).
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

/// Tuần tự hóa `cfg` sang JSON định dạng đẹp, giữ nguyên mọi khóa lạ có sẵn trong `existing_raw`.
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
        (
            "escRestoreRaw".into(),
            cfg.engine.esc_restore_raw.to_string(),
        ),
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
        (
            "uiLanguage".into(),
            json_escape(cfg.ui_language.as_config_str()),
        ),
        (
            "appearanceMode".into(),
            cfg.appearance.as_config_int().to_string(),
        ),
        ("macroInEnglish".into(), cfg.macro_in_english.to_string()),
        ("toggleSound".into(), cfg.toggle_sound.to_string()),
        ("launchAtLogin".into(), cfg.launch_at_login.to_string()),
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

/// Lưu `cfg` nguyên tử ra `path`: giữ bản sao lưu `.bak`, ghi vào tệp tạm riêng theo PID/số thứ tự,
/// đẩy xuống đĩa và đổi tên có thử lại để tránh lỗi khóa tệp tạm thời trên Windows.
pub fn save_config_atomic(path: &Path, cfg: &EnViRuntimeConfig) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let existing = if is_safe_regular_file(path, 1_048_576) {
        std::fs::read_to_string(path).ok()
    } else {
        None
    };
    let json = serialize_config(cfg, existing.as_deref());
    let pid = std::process::id();
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);

    if let Some(prev) = existing.as_deref() {
        if is_valid_config_object(prev) {
            let mut bak = path.as_os_str().to_os_string();
            bak.push(".bak");
            let bak = std::path::PathBuf::from(bak);
            let mut bak_tmp = path.as_os_str().to_os_string();
            bak_tmp.push(format!(".{pid}.{seq}.bak.tmp"));
            let bak_tmp = std::path::PathBuf::from(bak_tmp);
            if let Ok(mut bf) = create_private_new_file(&bak_tmp) {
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
    let write_res = (|| -> std::io::Result<()> {
        let mut f = create_private_new_file(&tmp)?;
        f.write_all(json.as_bytes())?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        // Dọn tệp tạm ngay khi đĩa đầy (ENOSPC) hoặc lỗi ghi để không rò tệp rác.
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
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

/// Tìm phần giá trị đứng ngay sau khóa JSON cấp 1 `"key":` (bỏ qua chuỗi nằm trong ngoặc kép).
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

/// Giải mã chuỗi JSON bắt đầu tại dấu `"` ở `start`, hỗ trợ `\"`, `\\`, `\n`, `\t` và `\uXXXX` (gồm surrogate).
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

/// Đọc trường boolean ở cấp ngoài cùng của JSON.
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

/// Đọc trường số nguyên ở cấp ngoài cùng của JSON.
pub fn parse_json_int(raw: &str, key: &str) -> Option<i64> {
    let v = find_json_value(raw, key)?;
    let num: String = v
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    num.parse().ok()
}

/// Đọc trường chuỗi ở cấp ngoài cùng của JSON.
pub fn parse_json_string(raw: &str, key: &str) -> Option<String> {
    let v = find_json_value(raw, key)?;
    parse_json_quoted(v, 0).map(|(s, _)| s)
}

/// Đọc đối tượng ánh xạ `string -> string` ở cấp ngoài cùng (vd `macros`).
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

/// Đọc mảng chuỗi `string[]` ở cấp ngoài cùng (vd `bypassApps`).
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
