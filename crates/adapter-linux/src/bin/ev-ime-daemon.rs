// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `ev-ime-daemon`: Offline line-protocol IPC daemon for Linux IBus / fcitx5 bridges.
//!
//! Protocol (stdin -> stdout, 1 command per line):
//! - `FOCUS <app_id> <is_password:0|1> <is_remote:0|1>` -> `EPOCH|<n>`
//! - `CHAR <single_utf8_char>` -> `PREEDIT|<text>` | `COMMIT|<text>` | `PASS` | `NOOP` | `HIDE`
//! - `SPACE` / `BACKSPACE` / `RESET` / `QUIT`

use std::io::{self, BufRead, Write};

use adapter_linux::{
    LinuxDirective, LinuxDisplayServer, LinuxImeFrontend, LinuxKeyEvent, LinuxSession,
    XKB_KEY_BACKSPACE, XKB_KEY_SPACE,
};
use ime_protocol::{InputMethod, KeyModifiers, LayoutConfig, RemoteCommitPolicy, TonePlacement};

fn parse_json_int(src: &str, key: &str) -> Option<u8> {
    let needle = format!("\"{key}\"");
    let after = src.split_once(&needle)?.1;
    let colon = after.split_once(':')?.1.trim_start();
    let digits: String = colon.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<u8>().ok()
}

fn parse_json_bool(src: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\"");
    let after = src.split_once(&needle)?.1;
    let val = after.split_once(':')?.1.trim_start();
    if val.starts_with("true") {
        Some(true)
    } else if val.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

/// Zero-dependency loader for `~/.config/ev/config.json` written by `ev-settings`.
fn load_linux_config() -> (LayoutConfig, bool) {
    let mut cfg = core_ime::HardwareTuning::detect().apply_to_config(LayoutConfig::default());
    let mut enabled = true;
    if let Ok(home) = std::env::var("HOME") {
        let path = std::path::PathBuf::from(home)
            .join(".config")
            .join("ev")
            .join("config.json");
        if let Ok(raw) = std::fs::read_to_string(path) {
            if let Some(m) = parse_json_int(&raw, "method") {
                cfg.method = match m {
                    1 => InputMethod::Vni,
                    2 => InputMethod::Viqr,
                    _ => InputMethod::Telex,
                };
            }
            if let Some(t) = parse_json_int(&raw, "modernTone") {
                cfg.tone_placement = if t == 0 {
                    TonePlacement::Classic
                } else {
                    TonePlacement::Modern
                };
            }
            if let Some(en) = parse_json_bool(&raw, "vietnameseEnabled") {
                enabled = en;
            }
            if let Some(sr) = parse_json_bool(&raw, "smartRestore") {
                cfg.smart_restore = sr;
            }
            if let Some(ac) = parse_json_bool(&raw, "autoCorrect") {
                cfg.auto_correct = ac;
            }
            if let Some(rm) = parse_json_int(&raw, "remoteMode") {
                cfg.remote_policy = if rm == 1 {
                    RemoteCommitPolicy::LocalSafeCommit
                } else {
                    RemoteCommitPolicy::PassThroughToRemote
                };
            }
        }
    }
    (cfg, enabled)
}

fn main() {
    let (init_cfg, mut vietnamese_enabled) = load_linux_config();
    let mut session = LinuxSession::new(
        init_cfg,
        LinuxImeFrontend::IBus,
        LinuxDisplayServer::Wayland,
    );
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut ts = 1u64;

    for line in stdin.lock().lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "QUIT" {
            break;
        }
        if trimmed == "RELOAD" {
            let (cfg, enabled) = load_linux_config();
            vietnamese_enabled = enabled;
            session = LinuxSession::new(cfg, LinuxImeFrontend::IBus, LinuxDisplayServer::Wayland);
            let _ = writeln!(out, "OK");
            let _ = out.flush();
            continue;
        }
        if trimmed == "RESET" {
            let _ = session.on_focus_out();
            let _ = writeln!(out, "HIDE");
            let _ = out.flush();
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("FOCUS ") {
            let mut parts = rest.split_whitespace();
            let app = parts.next().unwrap_or("unknown");
            let pw = parts.next().unwrap_or("0") == "1";
            let remote = parts.next().unwrap_or("0") == "1";
            let ep = session.on_focus_in(app, pw, remote);
            let _ = writeln!(out, "EPOCH|{ep}");
            let _ = out.flush();
            continue;
        }
        if !vietnamese_enabled {
            let _ = writeln!(out, "PASS");
            let _ = out.flush();
            continue;
        }

        let directive = if trimmed == "SPACE" {
            session.process_key(&LinuxKeyEvent {
                keysym: XKB_KEY_SPACE,
                keycode: 65,
                unicode_char: Some(' '),
                modifiers: KeyModifiers::default(),
                is_release: false,
                timestamp_ms: ts,
                rtt_ms: 1,
            })
        } else if trimmed == "BACKSPACE" {
            session.process_key(&LinuxKeyEvent {
                keysym: XKB_KEY_BACKSPACE,
                keycode: 22,
                unicode_char: None,
                modifiers: KeyModifiers::default(),
                is_release: false,
                timestamp_ms: ts,
                rtt_ms: 1,
            })
        } else if let Some(ch) = trimmed.strip_prefix("CHAR ").and_then(|s| s.chars().next()) {
            session.process_key(&LinuxKeyEvent {
                keysym: ch as u32,
                keycode: 0,
                unicode_char: Some(ch),
                modifiers: KeyModifiers::default(),
                is_release: false,
                timestamp_ms: ts,
                rtt_ms: 1,
            })
        } else {
            LinuxDirective::ForwardKeyEvent
        };
        ts = ts.saturating_add(10);

        match directive {
            LinuxDirective::UpdatePreedit { text, .. } => {
                let _ = writeln!(out, "PREEDIT|{text}");
            }
            LinuxDirective::CommitText { text, .. } => {
                let _ = writeln!(out, "COMMIT|{text}");
            }
            LinuxDirective::HidePreedit { .. } => {
                let _ = writeln!(out, "HIDE");
            }
            LinuxDirective::ConsumedNoOp => {
                let _ = writeln!(out, "NOOP");
            }
            LinuxDirective::ForwardKeyEvent | LinuxDirective::YieldToApp { .. } => {
                let _ = writeln!(out, "PASS");
            }
        }
        let _ = out.flush();
    }
}
