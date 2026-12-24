# EV Project Map

| Path | Responsibility | `unsafe` Policy |
|---|---|---|
| `crates/ime-protocol/` | Shared types (`EpochToken`, `CommitMode`, `FocusContext`, `InputEvent`, `ImeAction`, `RedactedRingBuffer`) | `#![forbid(unsafe_code)]` |
| `crates/core-ime/` | Pure Vietnamese IME engine (Telex/VNI/VIQR, `qu/gi`, Modern/Classic tones, Snapshot Undo, Smart Restore, `BoundedDictionary`, `HardwareTuning`) | `#![forbid(unsafe_code)]` |
| `crates/ev-wasm/` | Live WebAssembly build (`docs/ev_wasm.wasm`) powering interactive playground on GitHub Pages | `#![forbid(unsafe_code)]` |
| `crates/diag-harness/` | Deterministic replay simulator (50–400ms lag, mid-word focus loss, double-commit auto-yield) | `#![forbid(unsafe_code)]` |
| `crates/adapter-mac/` | macOS IMK/Menu-Bar controller + `Carbon::IsSecureEventInputEnabled()` + C-ABI (`include/vietime_mac.h`) | Isolated in `secure_input.rs` & `ffi.rs` |
| `crates/adapter-win/` | Windows TSF-first + `WH_KEYBOARD_LL` tray host (`EV.exe`) + `GetWindowTextW`/`GetClassNameW` + C-ABI (`include/vietime_win.h`) | Isolated in `win32_tray.rs`, `win_os.rs`, `ffi.rs` |
| `crates/adapter-linux/` | Linux IBus & fcitx5 (X11/Wayland) controller + `ev-ime-daemon` IPC binary | `#![forbid(unsafe_code)]` |
| `crates/adapter-mobile/` | Android `InputMethodService` & iOS Keyboard Extension (`256 KiB` cap, zero Full Access) | Isolated in `ffi.rs` |
| `macos/EVMenuBarApp/` | Unified macOS Menu-Bar `EV.app` host (`CGEventTap`, Tahoe Liquid Glass `PreferencesWindow.swift`, entitlements, 50ms AX timeout, Universal `arm64+x86_64` build script) | Swift C-ABI caller |
| `data/corpus/` | Offline Vietnamese/English dictionaries & literary regression corpus | Data |
| `packaging/{windows,linux,macos,ios,android}/` | Platform installers, Store manifests, IBus bridge, Windows Settings GUI, TSF DLL, Android/iOS bridges | Packaging |
| `docs/` | GitHub Pages (`index.html`, `ev_wasm.wasm`, `favicon.png`) + `docs/guides/` (Autopilot, Rules, Lessons, Invariants, Map, Proposals) + `docs/legal/` (Authors, Copyright, Notice, Citation) | Docs / Web |
| `scripts/` | Public installers (`install-*.sh/.ps1`), `autopilot.py` (self-heal + 14-shield audit), `verify.sh` (10 gates), `mutate-core.sh`, `sync-dictionaries.py`, `update-readme.py` | CI / Release |
| `scripts/dev/` | Local developer & maintenance helpers (`install-hooks.sh`, `setup-macos-local-cert.sh`, `auto-update-*`, `test-windows-host.ps1`) | Dev Helpers |
| `.github/workflows/` | `ci.yml` (3-OS matrix), `release.yml` (multi-OS artifacts + SHA256SUMS), `update-readme.yml`, `weekly-audit.yml` | CI/CD |
