// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `diag-harness`: Deterministic event-log replay engine for stress-testing `core-ime`
//! under high latency (50–400ms), mid-word focus changes, double-commit conflicts,
//! and redacted ring-buffer verification.

use core_ime::VietImeEngine;
use ime_protocol::{
    ConflictSignal, EpochToken, FocusContext, ImeAction, InputEvent, LayoutConfig, ResetReason,
};

/// Single scripted step in a deterministic replay scenario.
#[derive(Debug, Clone)]
pub enum ReplayStep {
    /// Switch active OS focus context (e.g. `WM_KILLFOCUS` / HWND change / RDP toggle).
    SetFocus(FocusContext),
    /// Feed a normalized input event (may carry stale `epoch` or high `rtt_ms`).
    Event(InputEvent),
    /// Inject an OS/editor-detected conflict signal (e.g. double-commit / preedit overlap).
    Conflict {
        epoch: EpochToken,
        signal: ConflictSignal,
    },
}

/// Per-event trace row indexed by `(focus_epoch, seq)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayTraceRow {
    pub epoch: EpochToken,
    pub rtt_ms: u32,
    pub action: ImeAction,
}

/// Aggregated replay metrics for verification gates and regression tracking.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReplayReport {
    pub total_events: usize,
    pub total_legacy_backspaces: usize,
    pub max_single_backspaces: usize,
    pub epoch_resets: usize,
    pub lag_resets: usize,
    pub cap_guard_resets: usize,
    pub auto_yields: usize,
    pub max_rtt_ms: u32,
    pub trace: Vec<ReplayTraceRow>,
}

/// Execute a deterministic replay scenario against a fresh `VietImeEngine`.
#[must_use]
pub fn run_replay(config: LayoutConfig, steps: &[ReplayStep]) -> (VietImeEngine, ReplayReport) {
    let mut engine = VietImeEngine::new(config);
    let mut focus = FocusContext::default();
    let mut report = ReplayReport::default();

    for step in steps {
        match step {
            ReplayStep::SetFocus(next_focus) => {
                focus = next_focus.clone();
            }
            ReplayStep::Event(ev) => {
                report.total_events += 1;
                if ev.rtt_ms > report.max_rtt_ms {
                    report.max_rtt_ms = ev.rtt_ms;
                }
                let action = engine.process_event(&focus, ev);
                record_action(&mut report, ev.epoch, ev.rtt_ms, action);
            }
            ReplayStep::Conflict { epoch, signal } => {
                let action = engine.report_conflict(&focus, *epoch, *signal);
                let rtt = match signal {
                    ConflictSignal::HighLatencyMs(ms) => *ms,
                    _ => 0,
                };
                record_action(&mut report, *epoch, rtt, action);
            }
        }
    }

    (engine, report)
}

fn record_action(report: &mut ReplayReport, epoch: EpochToken, rtt_ms: u32, action: ImeAction) {
    match &action {
        ImeAction::LegacyReplace { backspaces, .. } => {
            report.total_legacy_backspaces += *backspaces;
            if *backspaces > report.max_single_backspaces {
                report.max_single_backspaces = *backspaces;
            }
        }
        ImeAction::ResetWord { reason, .. } => match reason {
            ResetReason::EpochMismatch => report.epoch_resets += 1,
            ResetReason::LagThresholdExceeded => report.lag_resets += 1,
            ResetReason::BackspaceCapExceeded => report.cap_guard_resets += 1,
            _ => {}
        },
        ImeAction::YieldToApp { .. } => {
            report.auto_yields += 1;
        }
        _ => {}
    }
    report.trace.push(ReplayTraceRow {
        epoch,
        rtt_ms,
        action,
    });
}
