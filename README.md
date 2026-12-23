# EV

Bộ gõ tiếng Việt đa nền tảng viết bằng **Rust** (`zero-dependency` core, 100% offline, không telemetry).

- **Tải trực tiếp (GitHub Releases):** https://github.com/npst6/EV/releases/latest
- **Tác giả:** Nguyen Phuc Son Tung (`npst66@gmail.com`)
- **Bản quyền:** Copyright © 2026 Nguyen Phuc Son Tung — Dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).

## Cài đặt nhanh bằng 1 lệnh

### macOS (Apple Silicon / Intel)
```bash
curl -fsSL https://raw.githubusercontent.com/npst6/EV/main/scripts/install-macos.sh | bash
```
Hoặc tải trực tiếp `EV-macos-arm64.dmg` từ [Releases](https://github.com/npst6/EV/releases/latest), kéo `EV.app` vào `Input Methods`, rồi bật: **System Settings → Keyboard → Input Sources → `+` → Vietnamese → EV**.

### Windows (PowerShell)
```powershell
irm https://raw.githubusercontent.com/npst6/EV/main/scripts/install-windows.ps1 | iex
```
Hoặc tải trực tiếp `EV-windows-x64.zip` từ [Releases](https://github.com/npst6/EV/releases/latest).

### Linux (x86_64)
```bash
curl -fsSL https://raw.githubusercontent.com/npst6/EV/main/scripts/install-linux.sh | bash
```
Hoặc tải trực tiếp `EV-linux-x86_64.tar.gz` từ [Releases](https://github.com/npst6/EV/releases/latest).

## Build & Kiểm chứng từ mã nguồn

```bash
./scripts/verify.sh
./macos/VietImeApp/build_bundle.sh
./packaging/macos/build_dmg.sh
```

## Tính năng chính

- Telex (mở rộng `w`/`]`→`ư`, `[`→`ơ`, hoàn tác `ww`/`aaa`/`eee`/`ooo`/`ddd`/`aww`/`oww`/`uww`), VNI, VIQR · đặt dấu mới (`hoà/khoẻ/thuý`) & cũ (`hòa/khỏe/thúy`) · `qu/gi`, `đ/Đ`.
- Snapshot History Stack cho Backspace/Undo chính xác; Smart Restore cho code/URL/tiếng Anh + `RevertRaw`.
- Đồng bộ 2 chiều `focus_epoch + seq` + trần `max_backspaces_cap` chống xóa lan.
- Tự động `PassThrough` ở ô password / `Carbon::IsSecureEventInputEnabled()` / `ES_PASSWORD`; tự động `SafeCommit` qua RDP/RustDesk/AnyDesk/TeamViewer/VNC.
- 100% offline, lưu cấu hình cục bộ (`config.json`), `RedactedRingBuffer` ẩn ký tự, `BoundedDictionary` trần RAM cứng (`256 KiB` trên mobile).
