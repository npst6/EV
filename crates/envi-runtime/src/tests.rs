// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

use super::*;
use ime_protocol::{InputMethod, RemoteCommitPolicy, TonePlacement};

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
    // AltZ không được cướp phím Redo Ctrl+Shift+Z trong VS Code / Figma / Chrome.
    assert!(!ToggleHotkey::AltZ.matches_key(true, false, true, b'z'));
    assert!(ToggleHotkey::CtrlShiftZ.matches_key(true, false, true, b'z'));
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
    let m = parse_macro_lines("vn = Việt Nam\r\n  bad line\r\nhn=Hà Nội\r\n = x\r\na b = c\r\n");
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
    assert_eq!(
        ToggleHotkey::from_config_str("alt+shift"),
        ToggleHotkey::AltShift
    );
    assert_eq!(
        ToggleHotkey::from_config_str("opt+shift"),
        ToggleHotkey::AltShift
    );
    assert_eq!(ToggleHotkey::AltShift.as_config_str(), "alt+shift");
    assert_eq!(ToggleHotkey::AltShift.label(), "Alt+Shift");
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

#[test]
fn broken_braced_json_falls_back_to_bak_and_does_not_overwrite_bak() {
    let dir = std::env::temp_dir().join(format!("envi-bak-guard-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("config.json");
    let bak = dir.join("config.json.bak");
    let good = r#"{"schemaVersion": 1, "method": 1, "macros": {"vn": "Việt Nam"}}"#;
    assert!(std::fs::write(&bak, good).is_ok());
    assert!(std::fs::write(&path, "{ broken json }").is_ok());

    let loaded = load_config_with_backup(&path);
    assert_eq!(
        loaded.macros.get("vn").map(String::as_str),
        Some("Việt Nam")
    );

    // Lưu lại phải không được ghi đè `{ broken json }` lên `.bak` tốt.
    assert!(save_config_atomic(&path, &loaded).is_ok());
    let bak_after = std::fs::read_to_string(&bak).unwrap_or_default();
    assert_eq!(bak_after, good);
    let _ = std::fs::remove_dir_all(&dir);
}
