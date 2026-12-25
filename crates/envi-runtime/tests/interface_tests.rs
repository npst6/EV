// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Cài đặt hiển thị dùng chung khóa với bản Mac: đọc, ghi không được mất hay đổi nghĩa.

use envi_runtime::{
    parse_config_json, serialize_config, Appearance, EnViRuntimeConfig, UiLanguage,
};

#[test]
fn missing_keys_use_the_same_defaults_as_the_mac_app() {
    let cfg = parse_config_json("{}");
    assert_eq!(cfg.ui_language, UiLanguage::Auto);
    assert_eq!(cfg.appearance, Appearance::System);
    assert!(!cfg.macro_in_english);
    assert!(!cfg.toggle_sound);
    assert!(cfg.launch_at_login);
}

#[test]
fn mac_keys_round_trip_and_unknown_keys_survive() {
    let raw = r#"{"uiLanguage":"en","appearanceMode":2,"macroInEnglish":true,"toggleSound":true,
        "launchAtLogin":false,"badgeStyle":1,"knownRemoteHosts":["may-thu"]}"#;
    let cfg = parse_config_json(raw);
    assert_eq!(cfg.ui_language, UiLanguage::English);
    assert_eq!(cfg.appearance, Appearance::Dark);
    assert!(cfg.macro_in_english && cfg.toggle_sound && !cfg.launch_at_login);

    let saved = serialize_config(&cfg, Some(raw));
    assert_eq!(parse_config_json(&saved), cfg);
    for kept in [
        "\"uiLanguage\": \"en\"",
        "\"appearanceMode\": 2",
        "\"badgeStyle\": 1",
        "\"knownRemoteHosts\": [\"may-thu\"]",
    ] {
        assert!(saved.contains(kept), "mất {kept}");
    }
    assert_eq!(saved.matches("uiLanguage").count(), 1);
}

#[test]
fn strange_values_fall_back_to_following_the_system() {
    let cfg = parse_config_json(r#"{"uiLanguage":"xx","appearanceMode":9}"#);
    assert_eq!(cfg.ui_language, UiLanguage::Auto);
    assert_eq!(cfg.appearance, Appearance::System);
}

#[test]
fn macros_run_in_english_only_when_both_switches_are_on() {
    let mut cfg = EnViRuntimeConfig {
        macro_in_english: true,
        ..EnViRuntimeConfig::default()
    };
    assert!(!cfg.expands_macros_in_english(), "chưa có từ tắt nào");
    cfg.macros.insert("hn".to_owned(), "Hà Nội".to_owned());
    assert!(cfg.expands_macros_in_english());
    cfg.macro_enabled = false;
    assert!(!cfg.expands_macros_in_english());
}
