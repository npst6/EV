// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `ev-ime-daemon`: Tiến trình nền giao thức dòng offline cho cầu nối IBus / fcitx5 trên Linux.
//!
//! Giao thức (`stdin -> stdout`, mỗi dòng một lệnh):
//! - `FOCUS <app_id> <is_password:0|1> <is_remote:0|1>` -> `EPOCH|<n>`
//! - `CHAR <single_utf8_char>` -> `PREEDIT|<text>` | `COMMIT|<text>` | `PASS` | `NOOP` | `HIDE`
//! - `SPACE` / `BACKSPACE` / `RESET` / `QUIT`

use std::collections::BTreeMap;
use std::io::{self, BufRead, Read, Write};

use adapter_linux::{
    LinuxDirective, LinuxDisplayServer, LinuxImeFrontend, LinuxKeyEvent, LinuxSession,
    XKB_KEY_BACKSPACE, XKB_KEY_ESCAPE, XKB_KEY_SPACE,
};
use envi_runtime::{load_config_with_backup, load_linux_secret_key, unseal_linux_private};
use ime_protocol::{KeyModifiers, LayoutConfig};

struct LoadedLinuxConfig {
    cfg: LayoutConfig,
    enabled: bool,
    macros: BTreeMap<String, String>,
    bypass_apps: Vec<String>,
}

/// Nạp cấu hình `~/.config/ev/config.json` không phụ thuộc ngoài qua `envi_runtime`
/// (tự phục hồi `.json.bak`, giải mã khối `sealed` bằng `~/.local/share/ev/secret.key`
/// và giải mã đầy đủ `\uXXXX` theo RFC-8259).
fn load_linux_config() -> LoadedLinuxConfig {
    match std::env::var("HOME") {
        Ok(home) => load_linux_config_from(std::path::Path::new(&home)),
        Err(_) => {
            let cfg = core_ime::HardwareTuning::detect().apply_to_config(LayoutConfig::default());
            LoadedLinuxConfig {
                cfg,
                enabled: true,
                macros: BTreeMap::new(),
                bypass_apps: Vec::new(),
            }
        }
    }
}

/// Nạp cấu hình Linux ứng với thư mục `home` chỉ định (tách riêng để kiểm thử độc lập).
fn load_linux_config_from(home: &std::path::Path) -> LoadedLinuxConfig {
    let mut cfg = core_ime::HardwareTuning::detect().apply_to_config(LayoutConfig::default());
    let rt = load_config_with_backup(&home.join(".config").join("ev").join("config.json"));
    rt.apply_engine_settings(&mut cfg);
    // Ưu tiên giải mã `sealed` (định dạng `v1:...` trên Linux); cấu hình cũ bản rõ vẫn hoạt động.
    let (macros, bypass_apps) = if !rt.sealed.is_empty() {
        load_linux_secret_key(home)
            .and_then(|key| unseal_linux_private(&key, &rt.sealed))
            .unwrap_or((rt.macros, rt.bypass_apps))
    } else {
        (rt.macros, rt.bypass_apps)
    };
    LoadedLinuxConfig {
        cfg,
        enabled: rt.vietnamese_enabled,
        macros: if rt.macro_enabled {
            macros
        } else {
            BTreeMap::new()
        },
        bypass_apps,
    }
}

fn apply_linux_macros(session: &mut LinuxSession, macros: &BTreeMap<String, String>) {
    let dict = session.engine_mut().dictionary_mut();
    dict.clear();
    for (k, v) in macros {
        let _ = dict.insert(k.clone(), v.clone());
    }
}

#[cfg(test)]
fn verify_update_files(
    public_key: &[u8; 32],
    tag: &str,
    sums_path: &str,
    sig_path: &str,
    asset: &str,
    actual_sha: &str,
) -> bool {
    let (Ok(sums), Ok(sig)) = (std::fs::read(sums_path), std::fs::read(sig_path)) else {
        return false;
    };
    envi_runtime::verify_update(public_key, tag, &sums, &sig, asset, actual_sha)
}

fn verify_update_trusted_files(
    tag: &str,
    sums_path: &str,
    sig_path: &str,
    asset: &str,
    actual_sha: &str,
) -> bool {
    let (Ok(sums), Ok(sig)) = (std::fs::read(sums_path), std::fs::read(sig_path)) else {
        return false;
    };
    envi_runtime::verify_update_trusted(tag, &sums, &sig, asset, actual_sha)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--verify-update") {
        let ok = matches!(
            args.as_slice(),
            [_, _, tag, sums, sig, asset, sha]
                if verify_update_trusted_files(tag, sums, sig, asset, sha)
        );
        std::process::exit(if ok { 0 } else { 1 });
    }
    let loaded = load_linux_config();
    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    run_ipc_loop(&mut reader, &mut out, loaded);
}

/// Vòng lặp giao thức dòng IPC của `ev-ime-daemon` (tách riêng để kiểm thử đơn vị phủ kín mọi lệnh).
fn run_ipc_loop<R: BufRead, W: Write>(reader: &mut R, out: &mut W, loaded: LoadedLinuxConfig) {
    let mut vietnamese_enabled = loaded.enabled;
    let mut bypass_apps = loaded.bypass_apps;
    let mut active_app_bypassed = false;
    // Ghi nhớ trạng thái tiêu điểm hiện tại (app, ô mật khẩu, phiên từ xa) để lệnh RELOAD
    // không bao giờ xóa mất bảo vệ ô mật khẩu hay trạng thái điều khiển từ xa.
    let mut last_focus: Option<(String, bool, bool)> = None;
    let mut session = LinuxSession::new(
        loaded.cfg,
        LinuxImeFrontend::IBus,
        LinuxDisplayServer::Wayland,
    );
    apply_linux_macros(&mut session, &loaded.macros);
    let mut ts = 1u64;
    const MAX_IPC_LINE_BYTES: u64 = 16_384;
    let mut line = String::new();

    loop {
        line.clear();
        let Ok(n) = io::Read::by_ref(reader)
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
            if let Some((ref app, pw, remote)) = last_focus {
                active_app_bypassed = bypass_apps.iter().any(|b| b.eq_ignore_ascii_case(app));
                let _ = session.on_focus_in(app, pw, remote);
            }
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
            last_focus = Some((app.to_owned(), pw, remote));
            active_app_bypassed = bypass_apps.iter().any(|b| b.eq_ignore_ascii_case(app));
            let ep = session.on_focus_in(app, pw, remote);
            let _ = writeln!(out, "EPOCH|{ep}");
            let _ = out.flush();
            continue;
        }
        if let Some(word) = trimmed.strip_prefix("RECALL ") {
            if !vietnamese_enabled || active_app_bypassed || !session.recall_word(word.trim()) {
                let _ = writeln!(out, "PASS");
            } else {
                let _ = writeln!(out, "OK");
            }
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
        } else if trimmed == "ESCAPE" {
            session.process_key(&LinuxKeyEvent {
                keysym: XKB_KEY_ESCAPE,
                keycode: 9,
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

#[cfg(test)]
mod tests {
    use super::{run_ipc_loop, verify_update_files, LoadedLinuxConfig};
    use ime_protocol::LayoutConfig;
    use std::collections::BTreeMap;

    #[test]
    fn ipc_protocol_covers_all_commands_bypass_password_remote_and_recall() {
        let mut macros = BTreeMap::new();
        macros.insert("vn".to_owned(), "Việt Nam".to_owned());
        let loaded = LoadedLinuxConfig {
            cfg: LayoutConfig::default(),
            enabled: true,
            macros,
            bypass_apps: vec!["kitty".to_owned()],
        };
        let script = "\nFOCUS gedit 0 0\nCHAR v\nCHAR n\nSPACE\nCHAR c\nCHAR a\nBACKSPACE\nENTER\nRECALL chao\nCHAR f\nSPACE\nRESET\nFOCUS kitty 0 0\nCHAR a\nFOCUS firefox 1 0\nRECALL secret\nCHAR a\nFOCUS rustdesk 0 1\nCHAR a\nUNKNOWN\nRELOAD\nQUIT\n";
        let mut reader = std::io::Cursor::new(script.as_bytes());
        let mut out = Vec::new();
        run_ipc_loop(&mut reader, &mut out, loaded);
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("EPOCH|"), "missing EPOCH: {text}");
        assert!(
            text.contains("COMMIT|Việt Nam "),
            "missing macro commit: {text}"
        );
        assert!(
            text.contains("PREEDIT|chào"),
            "missing RECALL tone edit: {text}"
        );
        assert!(text.contains("HIDE"), "missing RESET HIDE: {text}");
        assert!(
            text.contains("PASS"),
            "missing PASS for bypass/password/remote: {text}"
        );
        assert!(text.contains("OK"), "missing OK for RECALL/RELOAD: {text}");
    }

    const TEST_KEY: [u8; 32] = [
        0x19, 0x2d, 0x14, 0xda, 0xb5, 0xd5, 0x03, 0xa0, 0x54, 0x50, 0xd5, 0x4a, 0x9d, 0xfa, 0xfc,
        0x4b, 0x10, 0x7b, 0x15, 0x49, 0x05, 0x44, 0xf0, 0xc6, 0x02, 0xf5, 0x97, 0x90, 0x23, 0x50,
        0x8f, 0xef,
    ];
    const TEST_SIG: [u8; 64] = [
        0xd2, 0xf9, 0xeb, 0x6b, 0x6f, 0x78, 0x35, 0xf2, 0x70, 0x2d, 0xad, 0x0d, 0x32, 0x43, 0x76,
        0x9b, 0x2b, 0x47, 0xd3, 0x38, 0xa3, 0xa3, 0xe0, 0xd0, 0x5d, 0xaa, 0x09, 0xd5, 0x24, 0xaf,
        0xa2, 0xe3, 0x2c, 0xa4, 0x68, 0xb3, 0x3b, 0x6a, 0xe9, 0x27, 0x7f, 0xec, 0x13, 0xc5, 0x0e,
        0x30, 0xdb, 0x68, 0xf1, 0x0a, 0x92, 0x72, 0x01, 0x34, 0x8c, 0x2a, 0x06, 0x15, 0xe3, 0x61,
        0xb6, 0x8c, 0x1f, 0x05,
    ];

    #[test]
    fn verify_update_files_accepts_signed_and_rejects_tampered() {
        let dir = std::env::temp_dir().join(format!("envi-daemon-upd-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let sums = dir.join("SHA256SUMS.txt");
        let sig = dir.join("SHA256SUMS.sig");
        let sums_body = format!(
            "{}  EnVi-Setup.exe\n{}  EnVi-macos-arm64.dmg\n",
            "a".repeat(64),
            "b".repeat(64)
        );
        let written = std::fs::write(&sums, sums_body.as_bytes()).is_ok()
            && std::fs::write(&sig, TEST_SIG).is_ok();
        assert!(written);
        let (Some(sums_s), Some(sig_s)) = (sums.to_str(), sig.to_str()) else {
            return;
        };
        assert!(verify_update_files(
            &TEST_KEY,
            "v9.9.9",
            sums_s,
            sig_s,
            "EnVi-Setup.exe",
            &"a".repeat(64),
        ));
        assert!(!verify_update_files(
            &TEST_KEY,
            "v9.9.9",
            sums_s,
            sig_s,
            "EnVi-Setup.exe",
            &"c".repeat(64),
        ));
        assert!(!verify_update_files(
            &TEST_KEY,
            "v9.9.10",
            sums_s,
            sig_s,
            "EnVi-Setup.exe",
            &"a".repeat(64),
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_linux_config_unseals_encrypted_macros_and_bypass_apps() {
        use super::load_linux_config_from;
        use envi_runtime::{linux_secret_key_path, seal_linux_private};
        use std::collections::BTreeMap;

        let home = std::env::temp_dir().join(format!("envi-daemon-sec-{}", std::process::id()));
        let cfg_dir = home.join(".config").join("ev");
        let key_path = linux_secret_key_path(&home);
        let _ = std::fs::create_dir_all(&cfg_dir);
        if let Some(parent) = key_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let key = [0x42u8; 32];
        let nonce = [0x11u8; 16];
        let mut macros = BTreeMap::new();
        macros.insert("vn".to_owned(), "Việt Nam".to_owned());
        let apps = vec!["code".to_owned()];
        let sealed = seal_linux_private(&key, &nonce, &macros, &apps);

        assert!(std::fs::write(&key_path, key).is_ok());
        let cfg_json = format!("{{\"macroEnabled\": true, \"sealed\": \"{sealed}\"}}");
        assert!(std::fs::write(cfg_dir.join("config.json"), cfg_json).is_ok());

        let loaded = load_linux_config_from(&home);
        assert_eq!(loaded.macros, macros);
        assert_eq!(loaded.bypass_apps, apps);

        // Xóa khóa: daemon vẫn nạp an toàn (danh sách rỗng, không hoảng loạn).
        let _ = std::fs::remove_file(&key_path);
        let without_key = load_linux_config_from(&home);
        assert!(without_key.macros.is_empty());
        assert!(without_key.bypass_apps.is_empty());

        let _ = std::fs::remove_dir_all(&home);
    }
}
