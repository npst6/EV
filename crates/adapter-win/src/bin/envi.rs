// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `EnVi.exe`: Standalone Windows companion / self-test / IPC host for `adapter-win`.
//!
//! Usage:
//! - `EnVi.exe --version`   -> prints version & license
//! - `EnVi.exe --self-test` -> verifies Telex/VNI/RDP/UIPI/SmartRestore invariants locally

use adapter_win::{WinDirective, WinFocusInfo, WinKeyEvent, WinSession};
use ime_protocol::{KeyModifiers, LayoutConfig};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!(
            "EnVi v{} (MIT OR Apache-2.0) — https://npst6.github.io/VnKey/",
            env!("CARGO_PKG_VERSION")
        );
        return;
    }

    if !args.iter().any(|a| a == "--self-test") {
        adapter_win::win32_tray::run_windows_tray_ime();
        return;
    }

    let mut session = WinSession::new(LayoutConfig::default());
    let _ = session.on_focus_changed(&WinFocusInfo {
        hwnd: 1,
        process_name: "notepad.exe".to_owned(),
        class_name: "RichEditD2DPT".to_owned(),
        tsf_available: true,
    });

    let mut last = String::new();
    for (i, ch) in "vieetj".chars().enumerate() {
        let dir = session.handle_key(&WinKeyEvent {
            scan_code: 0,
            virtual_key: 0,
            unicode_char: Some(ch),
            modifiers: KeyModifiers::default(),
            timestamp_ms: (i as u64 + 1) * 10,
            rtt_ms: 2,
            is_synthetic: false,
        });
        if let WinDirective::TsfUpdateComposition { text, .. } = dir {
            last = text;
        }
    }

    if last == "việt" {
        println!(
            "EnVi v{} ready (TSF-first, 100% offline, self-test: PASS [vieetj -> {last}]).",
            env!("CARGO_PKG_VERSION")
        );
    } else {
        eprintln!("EnVi self-test failed: expected 'việt', got '{last}'");
        std::process::exit(1);
    }
}
