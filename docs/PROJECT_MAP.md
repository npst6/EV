# EV Project Map

| Path | Responsibility | `unsafe` Policy |
|---|---|---|
| `crates/ime-protocol/` | Shared types (`EpochToken`, `CommitMode`, `FocusContext`, `InputEvent`, `ImeAction`, `RedactedRingBuffer`) | `#![forbid(unsafe_code)]` |
| `crates/core-ime/` | Pure Vietnamese IME engine (Telex/VNI/VIQR, `qu/gi`, Modern/Classic tones, Snapshot Undo, Smart Restore, `BoundedDictionary`) | `#![forbid(unsafe_code)]` |
| `crates/diag-harness/` | Deterministic replay simulator (50–400ms lag, mid-word focus loss, double-commit auto-yield) | `#![forbid(unsafe_code)]` |
| `crates/adapter-mac/` | macOS IMK controller + `Carbon::IsSecureEventInputEnabled()` + C-ABI (`include/vietime_mac.h`) | Isolated in `secure_input.rs` & `ffi.rs` |
| `crates/adapter-win/` | Windows TSF-first + controlled `LegacyInject` + UIPI + Clipboard Seq + C-ABI (`include/vietime_win.h`) | Isolated in `ffi.rs` |
| `crates/adapter-linux/` | Linux IBus & fcitx5 (X11/Wayland) + XKB keysym translator | `#![forbid(unsafe_code)]` |
| `crates/adapter-mobile/` | Android `InputMethodService` & iOS Keyboard Extension (`256 KiB` cap, zero Full Access) | `#![forbid(unsafe_code)]` |
| `macos/VietImeApp/` | Swift `IMKInputController` host + `Info.plist` + `EV.entitlements` + `build_bundle.sh` → `dist/EV.app` | Swift C-ABI caller |
| `packaging/{windows,linux,macos,ios}/` | Store manifests (MSIX, AppStream XML, Snapcraft, Homebrew Cask, DMG builder, iOS Extension) | Config / Scripts |
| `.github/workflows/` | `ci.yml` (3-OS test/clippy/bundle/security) & `release.yml` (tagged multi-OS artifacts + SHA256SUMS) | CI/CD |
| `scripts/verify.sh` | 1-command local verification gate mirroring CI | Shell |
