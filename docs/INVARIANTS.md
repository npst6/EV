# EV Global Invariants & Hard Limits

## 1. Safety Invariants (Never Violate)
1. **Zero Panic Across FFI:** Every `extern "C"` entry point wraps execution in `std::panic::catch_unwind` and checks every pointer for `NULL`.
2. **Zero `unwrap`/`expect`/`panic` in Runtime:** Enforced at compile time via `[workspace.lints.clippy]` and verified in CI (`security-invariants`).
3. **Epoch Monotonicity:** OS adapters MUST bump `focus_epoch` on every focus/window/caret/client change. Stale events (`event.epoch.focus_epoch != focus.focus_epoch`) MUST trigger `ResetWord` and emit **0 backspaces**.
4. **Hard Backspace Cap:** `LegacyInject` MUST NEVER emit `backspaces > config.max_backspaces_cap`. Exceeding the cap triggers `ResetWord { reason: BackspaceCapExceeded }`.
5. **Secure Input Pass-Through:** When `is_secure_input == true` (macOS `IsSecureEventInputEnabled`, Windows `ES_PASSWORD`, Linux `IBUS_INPUT_PURPOSE_PASSWORD`, iOS `isSecureTextEntry`), engine MUST return `PassThrough` and NEVER buffer, transform, or touch clipboard.
6. **Clipboard Sequence Guard:** Clipboard fallback is OFF by default, forbidden in secure input, and MUST check `GetClipboardSequenceNumber()` before restoring prior clipboard data.
7. **Hard RAM Ceiling:** `BoundedDictionary` enforces `max_dict_bytes` (clamped to `256 KiB` on mobile/iOS Keyboard Extension to prevent Jetsam OOM kills).
8. **100% Offline:** Zero network crates, zero telemetry, `RedactedRingBuffer` masks keystrokes (`'*'`) by default.

## 2. Quality Gates (Inspired by QLBH Engineering Discipline)
- **Red-Before-Fix:** Reproduce every bug with a failing test before fixing.
- **No Coverage Theater:** Tests must assert exact output strings, `focus_epoch`, `backspaces` bounds, and `ResetReason` — never weak `is_ok()`-only assertions.
- **3-OS CI Gate:** Every commit to `main` must pass `ubuntu-latest`, `macos-latest`, `windows-latest`, and `Privacy & Strict Rust Invariants`.
