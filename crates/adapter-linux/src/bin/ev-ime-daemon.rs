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

use std::collections::BTreeMap;
use std::io::{self, BufRead, Read, Write};

use adapter_linux::{
    LinuxDirective, LinuxDisplayServer, LinuxImeFrontend, LinuxKeyEvent, LinuxSession,
    XKB_KEY_BACKSPACE, XKB_KEY_SPACE,
};
use envi_runtime::load_config_with_backup;
use ime_protocol::{KeyModifiers, LayoutConfig};

struct LoadedLinuxConfig {
    cfg: LayoutConfig,
    enabled: bool,
    macros: BTreeMap<String, String>,
    bypass_apps: Vec<String>,
}

/// Zero-dependency loader backed by shared `envi_runtime` for `~/.config/ev/config.json`
/// (with `.json.bak` recovery and full RFC-8259 `\uXXXX` Unicode escape support).
fn load_linux_config() -> LoadedLinuxConfig {
    let mut cfg = core_ime::HardwareTuning::detect().apply_to_config(LayoutConfig::default());
    let rt = std::env::var("HOME")
        .ok()
        .map(|h| {
            load_config_with_backup(
                &std::path::PathBuf::from(h)
                    .join(".config")
                    .join("ev")
                    .join("config.json"),
            )
        })
        .unwrap_or_default();
    cfg.method = rt.engine.method;
    cfg.tone_placement = rt.engine.tone_placement;
    cfg.smart_restore = rt.engine.smart_restore;
    cfg.auto_correct = rt.engine.auto_correct;
    cfg.remote_policy = rt.engine.remote_policy;
    cfg.w_standalone_u_horn = rt.engine.w_standalone_u_horn;
    LoadedLinuxConfig {
        cfg,
        enabled: rt.vietnamese_enabled,
        macros: if rt.macro_enabled {
            rt.macros
        } else {
            BTreeMap::new()
        },
        bypass_apps: rt.bypass_apps,
    }
}

fn apply_linux_macros(session: &mut LinuxSession, macros: &BTreeMap<String, String>) {
    let dict = session.engine_mut().dictionary_mut();
    dict.clear();
    for (k, v) in macros {
        let _ = dict.insert(k.clone(), v.clone());
    }
}

fn main() {
    let loaded = load_linux_config();
    let mut vietnamese_enabled = loaded.enabled;
    let mut bypass_apps = loaded.bypass_apps;
    let mut active_app_bypassed = false;
    let mut session = LinuxSession::new(
        loaded.cfg,
        LinuxImeFrontend::IBus,
        LinuxDisplayServer::Wayland,
    );
    apply_linux_macros(&mut session, &loaded.macros);
    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut ts = 1u64;
    const MAX_IPC_LINE_BYTES: u64 = 16_384;
    let mut line = String::new();

    loop {
        line.clear();
        let Ok(n) = io::Read::by_ref(&mut reader)
            .take(MAX_IPC_LINE_BYTES)
            .read_line(&mut line)
        else {
            break;
        };
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "QUIT" {
            break;
        }
        if trimmed == "RELOAD" {
            let reloaded = load_linux_config();
            vietnamese_enabled = reloaded.enabled;
            bypass_apps = reloaded.bypass_apps;
            session = LinuxSession::new(
                reloaded.cfg,
                LinuxImeFrontend::IBus,
                LinuxDisplayServer::Wayland,
            );
            apply_linux_macros(&mut session, &reloaded.macros);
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
            active_app_bypassed = bypass_apps.iter().any(|b| b.eq_ignore_ascii_case(app));
            let ep = session.on_focus_in(app, pw, remote);
            let _ = writeln!(out, "EPOCH|{ep}");
            let _ = out.flush();
            continue;
        }
        if !vietnamese_enabled || active_app_bypassed {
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
        } else if trimmed == "ENTER" {
            session.process_key(&LinuxKeyEvent {
                keysym: 0xff0d, // XKB_KEY_Return
                keycode: 36,
                unicode_char: None,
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
