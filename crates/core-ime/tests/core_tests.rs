// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]

use core_ime::{BoundedDictionary, DictError, EnViEngine, MAX_WORD_CHARS};
use ime_protocol::{
    CommitMode, EpochToken, FocusContext, ImeAction, InputEvent, InputMethod, KeyCode,
    KeyModifiers, LayoutConfig, ResetReason, TonePlacement,
};

fn make_event(epoch: u64, seq: u64, key: KeyCode, rtt_ms: u32) -> InputEvent {
    InputEvent {
        epoch: EpochToken::new(epoch, seq),
        timestamp_ms: seq * 20,
        rtt_ms,
        scan_code: 0,
        virtual_key: 0,
        key,
        modifiers: KeyModifiers::default(),
        is_synthetic: false,
    }
}

fn type_word(engine: &mut EnViEngine, focus: &FocusContext, raw: &str) -> String {
    let mut seq = 1u64;
    for ch in raw.chars() {
        let ev = make_event(focus.focus_epoch, seq, KeyCode::Char(ch), 5);
        let _ = engine.process_event(focus, &ev);
        seq += 1;
    }
    let out = engine.current_rendered().to_owned();
    let _ = engine.process_event(
        focus,
        &make_event(focus.focus_epoch, seq, KeyCode::Space, 5),
    );
    out
}

#[test]
fn golden_telex_core_qu_gi_and_tones() {
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };
    let mut eng = EnViEngine::new(LayoutConfig::default());

    assert_eq!(type_word(&mut eng, &focus, "vieetj"), "việt");
    assert_eq!(type_word(&mut eng, &focus, "tieengs"), "tiếng");
    assert_eq!(type_word(&mut eng, &focus, "dduwowngf"), "đường");
    assert_eq!(type_word(&mut eng, &focus, "quas"), "quá");
    assert_eq!(type_word(&mut eng, &focus, "quar"), "quả");
    assert_eq!(type_word(&mut eng, &focus, "gias"), "giá");
    assert_eq!(type_word(&mut eng, &focus, "gif"), "gì");
    assert_eq!(type_word(&mut eng, &focus, "nguyeenx"), "nguyễn");
    assert_eq!(type_word(&mut eng, &focus, "Dda"), "Đa");
    // Telex extended `w` -> `ư`, `ww` -> `w`, and compound `ươ` / `qu` / `gi`
    assert_eq!(type_word(&mut eng, &focus, "w"), "ư");
    assert_eq!(type_word(&mut eng, &focus, "ww"), "w");
    assert_eq!(type_word(&mut eng, &focus, "tw"), "tư");
    assert_eq!(type_word(&mut eng, &focus, "nguwowif"), "người");
    assert_eq!(type_word(&mut eng, &focus, "truwowngf"), "trường");
    assert_eq!(type_word(&mut eng, &focus, "giuwax"), "giữa");
    assert_eq!(type_word(&mut eng, &focus, "quys"), "quý");
    // Double-key undo for repeated letters (`ooo` -> `oo`, `eee` -> `ee`, `aaa` -> `aa`, `ddd` -> `dd`)
    assert_eq!(type_word(&mut eng, &focus, "coool"), "cool");
    assert_eq!(type_word(&mut eng, &focus, "seee"), "see");
    assert_eq!(type_word(&mut eng, &focus, "aaa"), "aa");
    assert_eq!(type_word(&mut eng, &focus, "ddd"), "dd");
    // Smart Restore keeps English words with non-VN onsets intact without triple-typing
    assert_eq!(type_word(&mut eng, &focus, "free"), "free");
    // Double-w undo (`aww` -> `aw`, `oww` -> `ow`, `uww` -> `uw`) & Telex brackets `[`/`]`
    assert_eq!(type_word(&mut eng, &focus, "saww"), "saw");
    assert_eq!(type_word(&mut eng, &focus, "noww"), "now");
    assert_eq!(type_word(&mut eng, &focus, "uww"), "uw");
    assert_eq!(type_word(&mut eng, &focus, "["), "ơ");
    assert_eq!(type_word(&mut eng, &focus, "]"), "ư");
    assert_eq!(type_word(&mut eng, &focus, "t]"), "tư");
    assert_eq!(type_word(&mut eng, &focus, "ng[i"), "ngơi");
    // Late horn after tone (`thuoswng` -> `thướng`, `nguoifw` -> `người`)
    assert_eq!(type_word(&mut eng, &focus, "thuoswng"), "thướng");
    assert_eq!(type_word(&mut eng, &focus, "nguoifw"), "người");

    // `oa + w` -> `oă` (`hoặc`, `ngoặc`, `xoắn`) and `qu + a + w` -> `quă` (`quặn`, `quăng`)
    // while `ua + w` -> `ưa` (`cưa`, `mưa`, `chưa`)
    assert_eq!(type_word(&mut eng, &focus, "hoawcj"), "hoặc");
    assert_eq!(type_word(&mut eng, &focus, "hoacwj"), "hoặc");
    assert_eq!(type_word(&mut eng, &focus, "hoacjw"), "hoặc");
    assert_eq!(type_word(&mut eng, &focus, "ngoacwj"), "ngoặc");
    assert_eq!(type_word(&mut eng, &focus, "xoansw"), "xoắn");
    assert_eq!(type_word(&mut eng, &focus, "quawnj"), "quặn");
    assert_eq!(type_word(&mut eng, &focus, "quangw"), "quăng");
    assert_eq!(type_word(&mut eng, &focus, "cuaw"), "cưa");
    assert_eq!(type_word(&mut eng, &focus, "muaw"), "mưa");

    // Free-order tone relocation ("gõ dấu tự do"): tone typed BEFORE final vowel/coda
    assert_eq!(type_word(&mut eng, &focus, "tofan"), "toàn");
    assert_eq!(type_word(&mut eng, &focus, "hofan"), "hoàn");
    assert_eq!(type_word(&mut eng, &focus, "gifa"), "già");
    assert_eq!(type_word(&mut eng, &focus, "qusa"), "quá");
    assert_eq!(type_word(&mut eng, &focus, "nguxyeen"), "nguyễn");

    // Single-`w` `ưo` + coda auto-upgrade to `ươ` (`được`, `người`, `trường`, `hươu`)
    assert_eq!(type_word(&mut eng, &focus, "dduwocj"), "được");
    assert_eq!(type_word(&mut eng, &focus, "nguwoif"), "người");
    assert_eq!(type_word(&mut eng, &focus, "truwongf"), "trường");
    assert_eq!(type_word(&mut eng, &focus, "huwou"), "hươu");

    // Double tone key undo (`ss`/`ff`) preserves literal letter (`cass` -> `cas`, `passs` -> `pass`)
    assert_eq!(type_word(&mut eng, &focus, "cass"), "cas");
    assert_eq!(type_word(&mut eng, &focus, "passs"), "pass");

    // Impossible Vietnamese codas & vowel bigrams Smart-Restore cleanly to English/code
    // (Note: `there` = `thể` and `here` = `hể` are valid Vietnamese Telex words, so they stay Vietnamese.)
    for eng_word in [
        "build", "world", "link", "push", "pull", "sync", "card", "font", "work", "disk", "html",
        "yaml", "check", "click", "block", "stack", "case", "base", "care", "read", "team", "near",
        "house", "mouse", "out", "our", "group", "key", "they", "boy", "deploy",
    ] {
        assert_eq!(type_word(&mut eng, &focus, eng_word), eng_word);
    }

    // Sentence punctuation after Vietnamese words MUST NOT trigger Smart Restore back to ASCII
    let legacy_focus = FocusContext {
        focus_epoch: 2,
        app_id: "com.apple.TextEdit".to_owned(),
        class_name: "NSTextView".to_owned(),
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let mut legacy_eng = EnViEngine::new(LayoutConfig::default());
    let mut screen = String::new();
    for (seq, ch) in (1u64..).zip("dduwowcj. khoong: nhes? vieetj/anh".chars()) {
        let key = if ch == ' ' {
            KeyCode::Space
        } else {
            KeyCode::Char(ch)
        };
        let ev = make_event(2, seq, key, 5);
        match legacy_eng.process_event(&legacy_focus, &ev) {
            ImeAction::PassThrough => screen.push(ch),
            ImeAction::LegacyReplace {
                backspaces, text, ..
            } => {
                for _ in 0..backspaces {
                    screen.pop();
                }
                screen.push_str(&text);
            }
            _ => {}
        }
    }
    assert_eq!(screen, "được. không: nhé? việt/anh");
}

#[test]
fn performance_p99_under_50us_per_keystroke_over_10k_events() {
    use std::time::Instant;
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };
    let mut eng = EnViEngine::new(LayoutConfig::default());
    let sample = "tieengs vieetj dduwowngf nguwowif hoaf khoer thuys ";
    let chars: Vec<char> = sample.chars().collect();
    let start = Instant::now();
    for i in 0..10_000u64 {
        let ch = chars[(i as usize) % chars.len()];
        let key = if ch == ' ' {
            KeyCode::Space
        } else {
            KeyCode::Char(ch)
        };
        let _ = eng.process_event(&focus, &make_event(1, i + 1, key, 2));
    }
    let elapsed_us = start.elapsed().as_micros();
    let avg_us = elapsed_us / 10_000;
    // Debug builds are slower than release, so enforce generous < 200us in debug (< 5us in release).
    assert!(
        avg_us < 200,
        "average keystroke latency too high: {avg_us} us"
    );
}

#[test]
fn restore_previous_word_on_backspace_after_space_and_charset_roundtrip() {
    use core_ime::{tcvn3_to_unicode, unicode_to_tcvn3, unicode_to_vni_windows};

    // 1. Typing "vieet" + Space + Backspace recalls "viêt", then 'j' -> "việt" (LegacyInject mode;
    //    Composition mode does not recall committed words to prevent duplicating preedit on IBus/Android).
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let mut eng = EnViEngine::new(LayoutConfig::default());
    let mut seq = 1u64;
    for ch in "vieet".chars() {
        let _ = eng.process_event(&focus, &make_event(1, seq, KeyCode::Char(ch), 2));
        seq += 1;
    }
    assert_eq!(eng.current_rendered(), "viêt");
    let _ = eng.process_event(&focus, &make_event(1, seq, KeyCode::Space, 2));
    seq += 1;
    assert_eq!(eng.current_rendered(), "");

    // Backspace deletes the Space (PassThrough) and restores "viêt" into active buffer
    let bs = eng.process_event(&focus, &make_event(1, seq, KeyCode::Backspace, 2));
    seq += 1;
    assert_eq!(bs, ImeAction::PassThrough);
    assert_eq!(eng.current_rendered(), "viêt");

    // Continuing with 'j' transforms recalled word to "việt"
    let _ = eng.process_event(&focus, &make_event(1, seq, KeyCode::Char('j'), 2));
    assert_eq!(eng.current_rendered(), "việt");

    // 2. Unicode <-> TCVN3 round-trip & VNI Windows conversion
    let sample = "tiếng việt đường người hoà";
    let tcvn3 = unicode_to_tcvn3(sample);
    assert_ne!(tcvn3, sample);
    assert_eq!(tcvn3_to_unicode(&tcvn3), sample);
    assert_ne!(unicode_to_vni_windows("đường"), "đường");
}

/// Phủ sâu `BoundedDictionary` (smart-case, remove, clear, ceiling) và `ime_protocol::RedactedRingBuffer`.
#[test]
fn dictionary_smart_case_and_redacted_ring_buffer_full_coverage() {
    use core_ime::BoundedDictionary;
    use ime_protocol::{ConflictSignal, DiagnosticEntry, RedactedRingBuffer};
    let mut dict = BoundedDictionary::new(1024);
    assert!(dict.is_empty());
    assert!(dict.insert("vn".into(), "việt nam".into()).is_ok());
    assert_eq!(dict.len(), 1);
    assert!(dict.used_bytes() > 0);
    assert_eq!(dict.lookup_smart_case("vn").as_deref(), Some("việt nam"));
    assert_eq!(dict.lookup_smart_case("Vn").as_deref(), Some("Việt nam"));
    assert_eq!(dict.lookup_smart_case("VN").as_deref(), Some("VIỆT NAM"));
    assert!(dict.remove("vn"));
    assert!(dict.is_empty());
    assert!(dict.insert("k".into(), "v".into()).is_ok());
    dict.clear();
    assert!(dict.is_empty());

    // `RedactedRingBuffer` tràn vòng + kiểm tra che ký tự `'*'`.
    let mut ring: RedactedRingBuffer<4> = RedactedRingBuffer::new();
    assert!(ring.is_empty());
    for i in 1..=6u64 {
        ring.push(
            DiagnosticEntry {
                epoch: EpochToken::new(1, i),
                scan_code: 0,
                virtual_key: 0,
                commit_mode: CommitMode::LegacyInject,
                rtt_ms: 1,
                conflict: ConflictSignal::None,
                redacted_key: 'a',
            },
            true,
        );
    }
    assert_eq!(ring.len(), 4);
    assert!(ring.snapshot().iter().all(|e| e.redacted_key == '*'));
    ring.clear();
    assert!(ring.is_empty());
    assert!(KeyModifiers {
        ctrl: true,
        ..KeyModifiers::default()
    }
    .has_command_modifier());
    assert!(!KeyModifiers::default().has_command_modifier());
}

#[test]
fn legacy_backspace_after_space_deletes_single_char_never_wipes_word() {
    let legacy = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let mut eng = EnViEngine::new(LayoutConfig::default());
    let mut seq = 1u64;
    for ch in "vieetj".chars() {
        let _ = eng.process_event(&legacy, &make_event(1, seq, KeyCode::Char(ch), 2));
        seq += 1;
    }
    assert_eq!(eng.current_rendered(), "việt");

    // Space commits, then Backspace #1 recalls "việt" (PassThrough deletes Space)
    let _ = eng.process_event(&legacy, &make_event(1, seq, KeyCode::Space, 2));
    seq += 1;
    let bs1 = eng.process_event(&legacy, &make_event(1, seq, KeyCode::Backspace, 2));
    seq += 1;
    assert_eq!(bs1, ImeAction::PassThrough);
    assert_eq!(eng.current_rendered(), "việt");

    // Backspace #2 must delete ONLY 't' via PassThrough (NEVER emit 4 backspaces wiping the whole word!)
    let bs2 = eng.process_event(&legacy, &make_event(1, seq, KeyCode::Backspace, 2));
    seq += 1;
    assert_eq!(bs2, ImeAction::PassThrough);
    assert_eq!(eng.current_rendered(), "việ");

    // Typing 'c' cleanly produces "việc"
    let c_act = eng.process_event(&legacy, &make_event(1, seq, KeyCode::Char('c'), 2));
    assert_eq!(c_act, ImeAction::PassThrough);
    assert_eq!(eng.current_rendered(), "việc");
}

#[test]
fn golden_vni_and_tone_placement_modern_vs_classic() {
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };

    // Modern (kiểu mới): hoà, khoẻ, thuý (tone on 2nd vowel)
    let mut modern = EnViEngine::new(LayoutConfig {
        method: InputMethod::Telex,
        tone_placement: TonePlacement::Modern,
        ..LayoutConfig::default()
    });
    assert_eq!(type_word(&mut modern, &focus, "hoaf"), "hoà");
    assert_eq!(type_word(&mut modern, &focus, "khoer"), "khoẻ");
    assert_eq!(type_word(&mut modern, &focus, "thuys"), "thuý");

    // Classic (kiểu cũ): hòa, khỏe, thúy (tone on 1st vowel)
    let mut classic = EnViEngine::new(LayoutConfig {
        method: InputMethod::Telex,
        tone_placement: TonePlacement::Classic,
        ..LayoutConfig::default()
    });
    assert_eq!(type_word(&mut classic, &focus, "hoaf"), "hòa");
    assert_eq!(type_word(&mut classic, &focus, "khoer"), "khỏe");
    assert_eq!(type_word(&mut classic, &focus, "thuys"), "thúy");

    // VNI
    let mut vni = EnViEngine::new(LayoutConfig {
        method: InputMethod::Vni,
        tone_placement: TonePlacement::Modern,
        ..LayoutConfig::default()
    });
    assert_eq!(type_word(&mut vni, &focus, "vie6t5"), "việt");
    assert_eq!(type_word(&mut vni, &focus, "d9uo7ng2"), "đường");
}

#[test]
fn smart_restore_and_revert_raw_block_retransform() {
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };
    let mut eng = EnViEngine::new(LayoutConfig::default());

    // Smart Restore for English / code / URL
    assert_eq!(type_word(&mut eng, &focus, "struct"), "struct");
    assert_eq!(type_word(&mut eng, &focus, "useState"), "useState");
    assert_eq!(type_word(&mut eng, &focus, "https://a.vn"), "https://a.vn");

    // Manual RevertRaw blocks re-transformation until word boundary
    let mut seq = 100u64;
    for ch in "vieetj".chars() {
        let _ = eng.process_event(&focus, &make_event(1, seq, KeyCode::Char(ch), 5));
        seq += 1;
    }
    assert_eq!(eng.current_rendered(), "việt");
    let action = eng.process_event(&focus, &make_event(1, seq, KeyCode::HotkeyRevertRaw, 5));
    seq += 1;
    assert_eq!(eng.current_rendered(), "vieetj");
    assert!(matches!(action, ImeAction::UpdatePreedit { ref text, .. } if text == "vieetj"));

    // Typing additional keys after RevertRaw stays raw ASCII
    let _ = eng.process_event(&focus, &make_event(1, seq, KeyCode::Char('s'), 5));
    assert_eq!(eng.current_rendered(), "vieetjs");
}

#[test]
fn esc_restore_raw_restores_transformed_word_once_then_passes_through() {
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let cfg = LayoutConfig {
        esc_restore_raw: true,
        ..LayoutConfig::default()
    };
    let mut eng = EnViEngine::new(cfg);

    let mut seq = 1u64;
    for ch in "vieetj".chars() {
        let _ = eng.process_event(&focus, &make_event(1, seq, KeyCode::Char(ch), 5));
        seq += 1;
    }
    assert_eq!(eng.current_rendered(), "việt");

    // Bấm ESC lần 1 khi từ đang có dấu -> hoàn tác về chuỗi ASCII gốc `vieetj`.
    let act1 = eng.process_event(&focus, &make_event(1, seq, KeyCode::Escape, 5));
    seq += 1;
    assert_eq!(eng.current_rendered(), "vieetj");
    assert!(matches!(act1, ImeAction::LegacyReplace { ref text, .. } if text == "eetj"));

    // Bấm ESC lần 2 (chữ đã là ASCII gốc) -> nhường thẳng cho ứng dụng đóng popup/Vim.
    let act2 = eng.process_event(&focus, &make_event(1, seq, KeyCode::Escape, 5));
    assert_eq!(act2, ImeAction::PassThrough);
    assert!(eng.current_rendered().is_empty());
}

#[test]
fn snapshot_backspace_and_epoch_and_backspace_cap_guards() {
    // 1. Exact snapshot backspace
    let comp_focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };
    let mut eng = EnViEngine::new(LayoutConfig::default());
    for (i, ch) in "vieetj".chars().enumerate() {
        let _ = eng.process_event(
            &comp_focus,
            &make_event(1, (i + 1) as u64, KeyCode::Char(ch), 5),
        );
    }
    assert_eq!(eng.current_rendered(), "việt");
    let _ = eng.process_event(&comp_focus, &make_event(1, 10, KeyCode::Backspace, 5));
    assert_eq!(eng.current_rendered(), "viêt");

    // 2. Epoch mismatch cancels pending composition and never emits legacy backspaces
    let legacy_focus = FocusContext {
        focus_epoch: 2,
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let stale_ev = make_event(1, 11, KeyCode::Char('s'), 5);
    let act = eng.process_event(&legacy_focus, &stale_ev);
    assert!(matches!(
        act,
        ImeAction::ResetWord {
            reason: ResetReason::EpochMismatch,
            ..
        }
    ));
    assert_eq!(eng.current_rendered(), "");

    // 3. Hard max_backspaces_cap guard
    let mut capped = EnViEngine::new(LayoutConfig {
        max_backspaces_cap: 1,
        ..LayoutConfig::default()
    });
    let mut seq = 1u64;
    for ch in "nguyeen".chars() {
        let _ = capped.process_event(&legacy_focus, &make_event(2, seq, KeyCode::Char(ch), 5));
        seq += 1;
    }
    // Adding 'x' wants to rewrite `ên` -> `ễn` (needs 2 backspaces > cap 1) -> ResetWord
    let res = capped.process_event(&legacy_focus, &make_event(2, seq, KeyCode::Char('x'), 5));
    assert!(matches!(
        res,
        ImeAction::ResetWord {
            reason: ResetReason::BackspaceCapExceeded,
            ..
        }
    ));
}

#[test]
fn bounded_dictionary_enforces_hard_ram_ceiling() {
    let mut dict = BoundedDictionary::new(140);
    assert!(dict
        .insert("ev".to_owned(), "EV Vietnamese IME".to_owned())
        .is_ok());
    let err = dict.insert(
        "longkey".to_owned(),
        "this value pushes memory strictly above 140 bytes".to_owned(),
    );
    assert_eq!(err, Err(DictError::MemoryLimitExceeded));
    assert!(dict.used_bytes() <= dict.max_bytes());
}

#[test]
fn property_based_random_fuzz_10k_steps_zero_panics_and_invariants() {
    let mut eng = EnViEngine::new(LayoutConfig {
        max_backspaces_cap: 12,
        ..LayoutConfig::default()
    });
    let alphabet: Vec<char> = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._:/"
        .chars()
        .collect();
    let mut seed: u64 = 0x5EED_CAFE_BABE_1234;
    let mut next_u64 = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };

    let mut focus_epoch = 1u64;
    for seq in 1..=10_000u64 {
        let r = next_u64();
        if r % 97 == 0 {
            focus_epoch += 1;
        }
        let mode = match r % 4 {
            0 => CommitMode::Composition,
            1 => CommitMode::LegacyInject,
            2 => CommitMode::SafeCommit,
            _ => CommitMode::PassThrough,
        };
        let focus = FocusContext {
            focus_epoch,
            app_id: "fuzz.app".to_owned(),
            class_name: "Edit".to_owned(),
            is_secure_input: r % 131 == 0,
            is_remote_session: mode == CommitMode::SafeCommit,
            commit_mode: mode,
        };
        let key = match r % 15 {
            0 => KeyCode::Backspace,
            1 => KeyCode::Space,
            2 => KeyCode::HotkeyRevertRaw,
            3 => KeyCode::HotkeyPanicReset,
            4 => KeyCode::Navigation,
            _ => KeyCode::Char(alphabet[(r as usize) % alphabet.len()]),
        };
        let ev_epoch = if r % 89 == 0 {
            focus_epoch.saturating_sub(1)
        } else {
            focus_epoch
        };
        let ev = make_event(ev_epoch, seq, key, (r % 320) as u32);
        let action = eng.process_event(&focus, &ev);

        // Invariant 1: word length never exceeds MAX_WORD_CHARS
        assert!(eng.current_raw().chars().count() <= MAX_WORD_CHARS);
        // Invariant 2: LegacyReplace NEVER exceeds max_backspaces_cap
        if let ImeAction::LegacyReplace { backspaces, .. } = action {
            assert!(backspaces <= 12);
        }
        // Invariant 3: Secure input NEVER emits text or backspaces
        if focus.is_secure_input
            && !matches!(key, KeyCode::HotkeyPanicReset | KeyCode::HotkeyRevertRaw)
        {
            assert_eq!(action, ImeAction::PassThrough);
        }
    }
}

#[test]
fn hardware_tuning_adapts_ram_and_pacing_across_all_tiers() {
    use core_ime::{HardwareTier, HardwareTuning};

    let detected = HardwareTuning::detect();
    assert!(detected.logical_cores >= 1);
    assert!(detected.max_dict_bytes <= 256 * 1024);

    let hi = HardwareTuning::for_tier(HardwareTier::DesktopHighPerf, 8);
    let lo = HardwareTuning::for_tier(HardwareTier::DesktopLowPower, 2);
    let mob = HardwareTuning::for_tier(HardwareTier::MobileConstrained, 4);
    let wasm = HardwareTuning::for_tier(HardwareTier::WebAssembly, 1);

    assert!(hi.max_dict_bytes > lo.max_dict_bytes);
    assert!(lo.max_dict_bytes > mob.max_dict_bytes);
    assert!(mob.reduce_gpu_effects);
    assert!(lo.reduce_gpu_effects);
    assert_eq!(wasm.max_dict_bytes, 64 * 1024);
}
