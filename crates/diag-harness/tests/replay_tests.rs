// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]

use diag_harness::{run_replay, ReplayStep};
use ime_protocol::{
    CommitMode, ConflictSignal, EpochToken, FocusContext, ImeAction, InputEvent, KeyCode,
    KeyModifiers, LayoutConfig,
};

fn ev(epoch: u64, seq: u64, key: KeyCode, rtt_ms: u32) -> ReplayStep {
    ReplayStep::Event(InputEvent {
        epoch: EpochToken::new(epoch, seq),
        timestamp_ms: seq * 50,
        rtt_ms,
        scan_code: 0x1E,
        virtual_key: 0x41,
        key,
        modifiers: KeyModifiers::default(),
        is_synthetic: false,
    })
}

#[test]
fn replay_lag_50_to_400ms_triggers_clean_reset_without_runaway_backspaces() {
    let focus = FocusContext {
        focus_epoch: 1,
        app_id: "mstsc.exe".to_owned(),
        class_name: "TscShellContainerClass".to_owned(),
        is_secure_input: false,
        is_remote_session: true,
        commit_mode: CommitMode::LegacyInject,
    };
    let steps = vec![
        ReplayStep::SetFocus(focus),
        ev(1, 1, KeyCode::Char('t'), 50),
        ev(1, 2, KeyCode::Char('i'), 80),
        ev(1, 3, KeyCode::Char('e'), 120),
        // Spike to 400ms (> default 250ms max_lag_ms): must reset word cleanly, 0 destructive backspaces
        ev(1, 4, KeyCode::Char('e'), 400),
    ];

    let (engine, report) = run_replay(LayoutConfig::default(), &steps);
    assert_eq!(report.lag_resets, 1);
    assert_eq!(report.max_rtt_ms, 400);
    assert_eq!(engine.current_rendered(), "");
    // Privacy invariant: all ring-buffer entries are redacted
    for entry in engine.diagnostic_snapshot() {
        assert_eq!(entry.redacted_key, '*');
    }
}

#[test]
fn replay_mid_word_focus_loss_drops_stale_epoch_event() {
    let win_a = FocusContext {
        focus_epoch: 10,
        app_id: "chrome.exe".to_owned(),
        class_name: "Chrome_WidgetWin_1".to_owned(),
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let win_b = FocusContext {
        focus_epoch: 11,
        app_id: "code.exe".to_owned(),
        class_name: "Chrome_WidgetWin_1".to_owned(),
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };

    let steps = vec![
        ReplayStep::SetFocus(win_a),
        ev(10, 1, KeyCode::Char('v'), 10),
        ev(10, 2, KeyCode::Char('i'), 10),
        ev(10, 3, KeyCode::Char('e'), 10),
        // Focus switches to Window B (epoch 11), but stale event from epoch 10 arrives late
        ReplayStep::SetFocus(win_b),
        ev(10, 4, KeyCode::Char('e'), 90),
    ];

    let (engine, report) = run_replay(LayoutConfig::default(), &steps);
    assert_eq!(report.epoch_resets, 1);
    assert_eq!(report.total_legacy_backspaces, 0);
    assert_eq!(engine.state_epoch(), 11);
}

#[test]
fn replay_double_commit_conflict_triggers_auto_yield_for_app_profile() {
    let canvas_app = FocusContext {
        focus_epoch: 20,
        app_id: "figma.app".to_owned(),
        class_name: "WasmCanvas".to_owned(),
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };
    let steps = vec![
        ReplayStep::SetFocus(canvas_app.clone()),
        ev(20, 1, KeyCode::Char('a'), 10),
        ReplayStep::Conflict {
            epoch: EpochToken::new(20, 2),
            signal: ConflictSignal::DuplicateChar,
        },
        // Subsequent typing in same app+class must PassThrough automatically
        ev(20, 3, KeyCode::Char('a'), 10),
    ];

    let (engine, report) = run_replay(LayoutConfig::default(), &steps);
    assert_eq!(report.auto_yields, 1);
    assert!(engine.is_app_bypassed(&canvas_app));
    assert_eq!(
        report.trace.last().map(|r| &r.action),
        Some(&ImeAction::PassThrough)
    );
}
