#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Cổng chống tái diễn lỗi cũ (Rule #12) dùng chung cho cả local (`verify.sh`) và GitHub CI (`ci.yml`)."""

from __future__ import annotations

import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def main() -> int:
    lessons = ROOT / "docs/guides/LESSONS.md"
    if not lessons.exists() or len(lessons.read_text(encoding="utf-8").splitlines()) < 15:
        sys.stderr.write("FAIL: docs/guides/LESSONS.md missing or truncated\n")
        return 1

    checks = [
        ("crates/adapter-mac/src/imk_controller.rs", "com.carriez.rustdesk", "RustDesk macOS bundle ID"),
        ("macos/EnViMenuBarApp/Sources/RemoteTab.swift", "remotedesktop.google", "Chrome Remote Desktop URL marker"),
        ("macos/EnViMenuBarApp/Sources/EnViUpdaterAndActions.swift", "org.nspasteboard.TransientType", "Clipboard History privacy marker"),
        ("macos/EnViMenuBarApp/Sources/EnViEventTap.swift", "keyboardEventAutorepeat", "Game/Press-and-Hold auto-repeat bypass"),
        ("macos/EnViMenuBarApp/Sources/EnViConfig.swift", "config.json.bak", "Rolling config.json.bak recovery"),
        ("packaging/android/EnViInputMethodService.kt", "TYPE_MASK_CLASS", "Android URL vs numeric password class guard"),
        ("packaging/android/EnViInputMethodService.kt", "isRemoteDesktopApp", "Android Remote Desktop anti-conflict guard"),
        ("crates/adapter-win/src/win32_tray/tray_helpers.rs", "GetWindowTextW", "Windows kernel-only 0-IPC browser title guard (never blocks WH_KEYBOARD_LL)"),
        ("packaging/linux/ibus-engine-ev", "detect_linux_remote_session", "Linux X11/Wayland Remote Desktop anti-conflict guard"),
        ("packaging/linux/ibus-engine-ev", "select.select", "Linux IBus bounded daemon read timeout"),
        ("macos/EnViMenuBarApp/Sources/EnViEventTap.swift", "envi_mac_is_key_slip", "macOS drops accidental key repeats"),
        ("crates/adapter-win/src/win32_tray/hook.rs", "KeyPress::Slip", "Windows drops accidental key repeats"),
        ("packaging/linux/ibus-engine-ev", "is_slip(keycode", "Linux drops accidental key repeats"),
        ("scripts/install-linux.sh", 'rm -f "$HOME/.config/autostart/ev.desktop"', "Linux login never opens the Settings window"),
        ("packaging/linux/ibus-engine-ev", "_lost_daemon", "Linux keeps the word being typed when the daemon dies"),
        ("crates/adapter-win/src/win32_tray/updater.rs", "apply_engine_settings", "Windows applies every engine setting"),
        ("crates/adapter-linux/src/bin/ev-ime-daemon.rs", "apply_engine_settings", "Linux applies every engine setting"),
        ("crates/adapter-win/src/win32_tray/hook.rs", "hook_looks_dead", "Windows reconnects a dead keyboard hook"),
        ("macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift", "checkKeyDelivery", "macOS reconnects a deaf event tap"),
        ("crates/adapter-mac/src/imk_controller.rs", "KVK_ANSI_Z", "macOS Ctrl+Option+Z physical keycode guard"),
        ("macos/EnViMenuBarApp/Sources/EnViFocusAndRemote.swift", "TISCopyCurrentKeyboardInputSource", "macOS built-in VN IME auto-yield"),
        ("crates/adapter-win/src/win32_tray/tray_helpers.rs", "SetProcessDpiAwarenessContext", "Windows High-DPI awareness guard"),
        ("crates/adapter-win/src/settings/win/actions.rs", "win32_secret::save", "Windows Settings encrypted atomic config save"),
        ("crates/adapter-win/src/win32_secret.rs", "save_config_atomic", "Windows Settings atomic config save"),
        ("crates/envi-runtime/src/tests.rs", "disabled_macros_are_still_loaded_and_never_wiped_on_save", "Macros never wiped when disabled"),
        ("macos/EnViMenuBarApp/Sources/EnViFocusAndRemote.swift", "config.appInputStates[bundleId] ?? true", "macOS unknown app never inherits English"),
        ("crates/adapter-win/src/win32_tray/hook.rs", "envi_runtime::vietnamese_for_app", "Windows unknown app never inherits English"),
        ("docs/index.html", "envi_wasm.wasm?v=", "Website WASM cache-busting query string"),
        (".github/workflows/release.yml", "macos-15", "Supported GitHub macOS arm64 runner"),
        ("crates/adapter-win/src/win32_tray/updater.rs", "WinHttpQueryHeaders", "Windows updater checks HTTP 200 status"),
        ("macos/EnViMenuBarApp/Sources/SuggestionField.swift", "CGDisplayBounds", "macOS launcher uses Quartz display bounds"),
        (".markdownlint.json", '"MD060": false', "Markdownlint config suppresses compact table spam"),
        ("scripts/autopilot.py", "## 1. Chỉ số Sức khỏe Hệ thống\n\n| Chỉ số", "Autopilot generates markdownlint-clean proposals"),
        (".github/workflows/ci.yml", "$PSNativeCommandUseErrorActionPreference = $true", "Windows pwsh CI never swallows native command failures"),
        ("scripts/dev/test-windows-typing.ps1", "    Wait-Ready $File", "Windows typing test waits until the target really receives keys"),
        ("crates/adapter-win/src/win32_tray/updater.rs", "quiet_command(tar)", "Portable updater runs tar.exe with null std handles"),
        ("crates/adapter-win/src/win32_tray/updater.rs", "release_instance_lock();\n", "Portable updater frees the instance lock before relaunch"),
        ("packaging/linux/ibus-engine-ev", "if not self._surrounding_fresh:", "IBus never recalls another field's surrounding text"),
        (".github/workflows/ci.yml", "scripts/dev/test-linux-ibus.sh", "CI types through a real IBus session"),
        ("macos/EnViMenuBarApp/Tests/SettingsLayoutTests.swift", "let deadline = Date().addingTimeInterval(3)", "macOS settings test waits for the page instead of a fixed sleep"),
        ("crates/adapter-win/src/win32_tray/hook.rs", "should_clear_browser_suggestion", "Windows clears selected inline suggestions in web inputs without touching Docs/Notion"),
        ("crates/adapter-win/src/win32_focus.rs", "PAGE_WEB_INPUT_SELECTED", "Windows UIA distinguishes selected web input suggestions"),
        ("packaging/linux/ibus-engine-ev", "should_commit_after_burst", "Linux IBus keeps FIFO order for printable keys right after commit_text"),
        ("packaging/windows/EnVi.iss", r'Name: "{app}\EV.exe"', "Windows installer cleans up legacy EV.exe"),
        ("crates/adapter-win/build.rs", "envi_icon.res", "Windows EnVi.exe embeds its PE icon resource all-in-one"),
        ("crates/adapter-win/src/win32_tray/window.rs", "THREAD_PRIORITY_TIME_CRITICAL", "Windows keyboard hook runs at time-critical priority"),
        ("crates/adapter-win/src/win32_tray/tray_helpers.rs", "spawn_keep_warm", "Windows keeps core-ime & dictionaries warm in RAM"),
        ("crates/adapter-win/src/win32_tray/hook.rs", "is_stale_key_event", "Windows drops stale >800ms key events during system freeze"),
        (".github/workflows/daily-maintenance.yml", "cron:", "Daily automated maintenance and GitHub reporting workflow"),
        ("packaging/linux/ev_settings_data.py", "HOTKEY_VALUES", "Linux Settings exposes toggleHotkey matching Windows/macOS"),
        ("crates/adapter-win/src/win32_tray/updater.rs", "CanUploadToCloudClipboard", "Windows clipboard conversion keeps Remote Desktop clipboard listeners working"),
        ("packaging/windows/EnVi.iss", "CloseApplications=no", "Windows 1-click installer disables RestartManager wpPreparing page that hides NextButton"),
        ("packaging/windows/EnVi.iss", "DirExistsWarning=no", "Windows 1-click installer never pops up folder-exists confirmation"),
        ("packaging/windows/EnVi.iss", "UsePreviousAppDir=no", "Windows 1-click installer always installs cleanly to DefaultDirName without prompting"),
        ("packaging/windows/EnVi.iss", "function InitializeSetup: Boolean;", "Windows installer kills running EnVi.exe in InitializeSetup before wizard starts"),
        ("packaging/windows/EnVi.iss", "WizardForm.NextButton.BringToFront;", "Windows installer keeps NextButton/Install visible above OuterNotebook"),
        ("packaging/windows/EnVi.iss", "if (not WizardSilent) and (CurPageID < wpInstalling) then", "Windows 1-click installer auto-advances every pre-install page in interactive mode"),
        ("scripts/install-macos.sh", "xattr -dr com.apple.quarantine", "macOS installer clears quarantine attribute for zero-prompt first launch"),
        ("scripts/install-linux.sh", "ibus engine ev-telex", "Linux installer activates ev-telex immediately without manual clicks"),
        ("crates/adapter-win/src/win32_tray/updater.rs", "EnVi-windows-arm64.zip", "Windows portable updater selects ARM64 archive on aarch64"),
        ("crates/adapter-win/src/settings/win/quick_menu.rs", "WM_MOUSELEAVE", "Windows Quick Tray Popup clears hover state cleanly on mouse leave"),
        ("crates/adapter-win/src/settings/win/quick_menu.rs", "WM_SETTINGCHANGE", "Windows Quick Tray Popup follows live OS Light/Dark changes"),
        ("crates/adapter-win/src/win32_startup.rs", "promote_tray_icon_in_background", "Windows 11 auto-pins EnVi tray icon out of overflow chevron"),
        ("macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift", "item.autosaveName", "macOS keeps EnVi menu bar icon stably pinned across restarts"),
        ("crates/adapter-win/src/settings/pages.rs", "Cập nhật phần mềm", "Windows About page exposes Software Update button"),
        ("macos/EnViMenuBarApp/Sources/SettingsPages.swift", "Cập nhật phần mềm", "macOS About page exposes Software Update button"),
        ("crates/adapter-win/src/win32_tray/hook.rs", "fn is_mod_down(", "Windows hook checks both GetAsyncKeyState and GetKeyState so remote Ctrl+C/Cmd+C never gets swallowed"),
        ("crates/adapter-win/src/win32_tray/hook.rs", "fn is_mod_down_tracked(", "Windows hook also tracks modifier keydown/keyup in key_is_down to beat SendInput race from Chrome Remote Desktop"),
        ("crates/adapter-win/src/win32_tray/hook.rs", "VK_LMENU", "Windows hook checks left/right Shift and Alt and passes Alt+*/Ctrl+LAlt+*/Win+* through immediately"),
        ("crates/adapter-win/src/win32_tray/hook.rs", "VK_INSERT", "Windows hook resets composing word on Shift+Insert paste in terminals and remote apps"),
        ("crates/adapter-win/src/win32_tray/hook.rs", "WM_LBUTTONUP", "Windows mouse hook resets word and caret cache on drag-select release before Backspace"),
        ("macos/EnViMenuBarApp/Sources/EnViEventTap.swift", "if isCmd || isCtrl {", "macOS EventTap passes all Cmd+* and Ctrl+* (including Ctrl+Shift+C/V) through immediately for 2-way remote copy/paste"),
        ("macos/EnViMenuBarApp/Sources/EnViUpdaterAndActions.swift", "https://github.com/npst6/EnVi/releases/latest", "macOS auto-updater avoids api.github.com 60 req/h rate limit"),
        ("scripts/install-macos.sh", 'if [ -z "${1:-}" ]; then', "macOS in-app auto-update skips launchctl bootout so launchd does not kill installer mid-update"),
        ("crates/adapter-win/src/win32_tray/updater.rs", "/npst6/EnVi/releases/latest", "Windows auto-updater avoids api.github.com 60 req/h rate limit"),
        ("crates/adapter-win/src/win32_tray/updater.rs", "verify_update_trusted(", "Windows updater supports zero-downtime dual-key rotation"),
        ("crates/adapter-mac/src/ffi.rs", "verify_update_trusted(", "macOS updater supports zero-downtime dual-key rotation"),
        ("crates/adapter-linux/src/bin/ev-ime-daemon.rs", "verify_update_trusted(", "Linux updater supports zero-downtime dual-key rotation"),
    ]
    for rel, needle, label in checks:
        txt = (ROOT / rel).read_text(encoding="utf-8")
        if needle not in txt:
            sys.stderr.write(f"FAIL: Anti-regression guard missing '{needle}' ({label}) in {rel}\n")
            return 1

    # Chốt chống tái phát cảnh báo Markdown (MD022/MD034/MD038) ngoại tuyến không cần Node.
    import re
    md_files = sorted(
        p for p in ROOT.rglob("*.md")
        if ".git" not in p.parts and "target" not in p.parts and "dist" not in p.parts and "node_modules" not in p.parts
    )
    for md in md_files:
        rel_md = md.relative_to(ROOT).as_posix()
        lines = md.read_text(encoding="utf-8").splitlines()
        in_fence = False
        for i, ln in enumerate(lines, 1):
            stripped = ln.strip()
            if stripped.startswith("```"):
                in_fence = not in_fence
                continue
            if in_fence:
                continue
            # MD022: sau tiêu đề Markdown phải có dòng trống (trừ cuối tệp).
            if re.match(r"^#{1,6}\s+\S", ln) and i < len(lines) and lines[i].strip() != "":
                sys.stderr.write(f"FAIL: MD022 missing blank line after heading at {rel_md}:{i}\n")
                return 1
            # MD038: không để khoảng trắng sát đầu/cuối bên trong cặp backtick đơn.
            for m in re.finditer(r"(?<!`)`([^`]+)`(?!`)", ln):
                inner = m.group(1)
                if inner != inner.strip() and inner.strip() != "":
                    sys.stderr.write(f"FAIL: MD038 leading/trailing space in code span at {rel_md}:{i}\n")
                    return 1
            # MD034: không để email/URL trần ngoài thẻ <...>, link [...](...) hoặc backticks.
            no_code = re.sub(r"`[^`]*`", "", ln)
            no_links = re.sub(r"!\[[^\]]*\]\([^)]*\)", "", no_code)
            no_links = re.sub(r"\[[^\]]*\]\([^)]*\)", "", no_links)
            no_angles = re.sub(r"<[^>]+>", "", no_links)
            if re.search(r"https?://\S+", no_angles) or re.search(r"\b[\w.+-]+@[\w-]+\.[\w.-]+\b", no_angles):
                sys.stderr.write(f"FAIL: MD034 bare URL or email at {rel_md}:{i}\n")
                return 1

    for ps1 in ("scripts/verify.ps1",):
        raw = (ROOT / ps1).read_bytes()
        if not raw.startswith(b"\xef\xbb\xbf"):
            sys.stderr.write(f"FAIL: Missing UTF-8 BOM on {ps1} (breaks Vietnamese in Windows PowerShell 5.1)\n")
            return 1
    # `install-windows.ps1` chạy qua `irm ... | iex`: PowerShell 5.1 lỗi đỏ ở dòng 1 nếu tệp có UTF-8 BOM.
    if (ROOT / "scripts/install-windows.ps1").read_bytes().startswith(b"\xef\xbb\xbf"):
        sys.stderr.write("FAIL: scripts/install-windows.ps1 must NOT have UTF-8 BOM (breaks irm | iex in PowerShell 5.1)\n")
        return 1

    # Chốt đồng bộ khóa công khai Ed25519 trên cả 4 tệp (update.rs + 3 script cài đặt OS).
    upd_rs = (ROOT / "crates/envi-runtime/src/update.rs").read_text(encoding="utf-8")
    m_pub = re.search(r"UPDATE_PUBLIC_KEY:\s*\[u8;\s*32\]\s*=\s*\[(.*?)\];", upd_rs, re.S)
    if not m_pub:
        sys.stderr.write("FAIL: Cannot parse UPDATE_PUBLIC_KEY in update.rs\n")
        return 1
    pub_bytes = [int(x, 16) for x in re.findall(r"0x([0-9a-fA-F]{2})", m_pub.group(1))]
    pub_hex = bytes(pub_bytes).hex()
    pub_ps1 = ",".join(f"0x{b:02x}" for b in pub_bytes)
    for rel_sc, expected in (
        ("scripts/install-macos.sh", pub_hex),
        ("scripts/install-linux.sh", pub_hex),
        ("scripts/install-windows.ps1", pub_ps1),
    ):
        if expected not in (ROOT / rel_sc).read_text(encoding="utf-8"):
            sys.stderr.write(f"FAIL: Public key mismatch in {rel_sc} (out of sync with UPDATE_PUBLIC_KEY)\n")
            return 1

    # Cấm gắn ExcludeClipboardContentFromMonitorProcessing vì nó chặn Chrome Remote Desktop / RustDesk đồng bộ Clipboard ngược.
    updater_txt = (ROOT / "crates/adapter-win/src/win32_tray/updater.rs").read_text(encoding="utf-8")
    if '"ExcludeClipboardContentFromMonitorProcessing"' in updater_txt:
        sys.stderr.write("FAIL: updater.rs must not set ExcludeClipboardContentFromMonitorProcessing (breaks remote clipboard sync)\n")
        return 1

    print(f"LESSONS_GUARD_OK ({len(checks)} critical past-bug invariants verified)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
