# EV

Bộ gõ tiếng Việt đa nền tảng viết bằng **Rust** (`zero-dependency` core, 100% offline, không telemetry).

- **Repository:** https://github.com/npst6/EV
- **Tác giả:** Nguyen Phuc Son Tung (`npst66@gmail.com`)
- **Bản quyền:** Copyright © 2026 Nguyen Phuc Son Tung — Dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).

## Build & Test

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --release
```

### Đóng gói & cài trên macOS (`EV.app`)

```bash
./macos/VietImeApp/build_bundle.sh
cp -R dist/EV.app "$HOME/Library/Input Methods/EV.app"
```
Bật trong **System Settings → Keyboard → Input Sources → `+` → Vietnamese → EV**.

## Cấu trúc Workspace

- `crates/ime-protocol` — Giao thức chung (`EpochToken`, `CommitMode`, `FocusContext`, `InputEvent`, `ImeAction`, `RedactedRingBuffer`).
- `crates/core-ime` — State machine tiếng Việt thuần Rust (`#![forbid(unsafe_code)]`, 0 `unwrap`/`expect`/`panic`).
- `crates/diag-harness` — Replay harness giả lập lag 50–400ms, mất focus giữa từ, double-commit.
- `crates/adapter-mac` + `macos/VietImeApp` — macOS Input Method Kit (`EV.app`) + `Carbon::IsSecureEventInputEnabled()`.
- `crates/adapter-win` — Windows TSF-first + `LegacyInject` có kiểm soát + UIPI/Admin & `GetClipboardSequenceNumber`.
- `crates/adapter-linux` — IBus & fcitx5 (X11/Wayland).
- `crates/adapter-mobile` — Android `InputMethodService` & iOS Keyboard Extension (trần RAM 256 KiB, không cần Full Access).

## Tính năng chính

- Telex, VNI, VIQR · đặt dấu kiểu mới (`hoà/khoẻ/thuý`) & kiểu cũ (`hòa/khỏe/thúy`) · xử lý `qu/gi`, `đ/Đ`.
- Snapshot History Stack cho Backspace/Undo chính xác; Smart Restore cho code/URL/từ ngoại lai + `RevertRaw`.
- Đồng bộ 2 chiều `focus_epoch + seq` + trần `max_backspaces_cap` chống xóa lan sang từ/dòng khác.
- Tự động `PassThrough` ở ô password / Secure Event Input; tự động `SafeCommit` khi dùng RDP/RustDesk/AnyDesk/TeamViewer/VNC.
- Tự động `AutoYield` theo `app_id + class_name` khi phát hiện xung đột preedit/đúp chữ; `RedactedRingBuffer` ẩn ký tự mặc định.
