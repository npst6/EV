# EV

[![CI](https://github.com/npst6/EV/actions/workflows/ci.yml/badge.svg)](https://github.com/npst6/EV/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/npst6/EV?display_name=tag&color=e53935)](https://github.com/npst6/EV/releases/latest)
[![License](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue.svg)](docs/legal/COPYRIGHT)
[![Website](https://img.shields.io/badge/web-npst6.github.io%2FEV-success.svg)](https://npst6.github.io/EV/)

Bộ gõ tiếng Việt đa nền tảng viết bằng **Rust** (`zero-dependency` core, **100% offline**, không telemetry, không quảng cáo).

- **Phiên bản mới nhất:** `v0.9.13` · [Tải bản phát hành](https://github.com/npst6/EV/releases/latest) · [Gõ thử trực tiếp (WebAssembly)](https://npst6.github.io/EV/)
- **Tác giả duy nhất:** [Nguyen Phuc Son Tung](docs/legal/AUTHORS.md) (`npst66@gmail.com`)
- **Bản quyền:** Copyright © 2026 Nguyen Phuc Son Tung — Dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE) ([COPYRIGHT](docs/legal/COPYRIGHT) · [NOTICE](docs/legal/NOTICE) · [CITATION.cff](docs/legal/CITATION.cff)).

## Cài đặt nhanh bằng 1 lệnh

### macOS (Apple Silicon / Intel)
```bash
curl -fsSL https://raw.githubusercontent.com/npst6/EV/main/scripts/install-macos.sh | bash
```
Tự cài vào `/Applications/EV.app` và hiển thị ngay biểu tượng **V / E** trên thanh menu (hoặc tải [EV-macos-arm64.dmg](https://github.com/npst6/EV/releases/latest) kéo vào `Applications`).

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

## Tính năng chính

- **Kiểu gõ & Bảng mã:** Telex (mở rộng `w`/`]`→`ư`, `[`→`ơ`, hoàn tác `ww`/`aaa`/`eee`/`ooo`/`ddd`/`aww`/`oww`/`uww`), VNI, VIQR · đặt dấu kiểu mới (`hoà/khoẻ/thuý`) & kiểu cũ (`hòa/khỏe/thúy`) · chuyển mã Unicode ↔ TCVN3 ↔ VNI Windows.
- **Snapshot Undo & Smart Restore:** Hoàn nguyên chính xác theo ngăn xếp snapshot; tự bảo toàn tiếng Anh, code, URL + phím `RevertRaw`.
- **Chống xóa lan & xung đột:** Đồng bộ 2 chiều `focus_epoch + seq`, trần cứng `max_backspaces_cap`, tự nhận diện ứng dụng điều khiển từ xa (`SafeCommit`) và loại trừ theo từng ứng dụng.
- **Bảo mật & Riêng tư tuyệt đối:** 100% offline, không quyền mạng, tự động `PassThrough` ở ô mật khẩu (`IsSecureEventInputEnabled` / `ES_PASSWORD` / `isSecureTextEntry`), `RedactedRingBuffer` ẩn ký tự, `BoundedDictionary` trần RAM cứng (`256 KiB` trên di động).

## Kiến trúc Workspace (`8` crates)

| Crate | Vai trò |
|---|---|
| `ime-protocol` | Giao thức chuẩn hóa sự kiện phím, `focus_epoch`, `CommitMode`, `LayoutConfig` |
| `core-ime` | Lõi bộ gõ tiếng Việt zero-dep (Telex/VNI/VIQR, Snapshot Undo, Smart Restore, chuyển mã) |
| `diag-harness` | Bộ mô phỏng replay lag 50–400ms, mất focus, race condition & xuất log ẩn danh |
| `adapter-mac` | Adapter macOS (CGEventTap / IMK, `IsSecureEventInputEnabled`, C-ABI an toàn) |
| `adapter-win` | Adapter Windows (TSF / Win32, chống UIPI, RDP SafeCommit, Clipboard guard) |
| `adapter-linux` | Adapter Linux (IBus / fcitx5 cho X11 & Wayland + `ev-ime-daemon`) |
| `adapter-mobile` | Adapter iOS / Android (trần RAM cứng 256 KiB, không đòi Full Access) |
| `ev-wasm` | Biên dịch lõi Rust sang WebAssembly cho bản gõ thử trực tiếp 100% offline |

## Build & Kiểm chứng từ mã nguồn

```bash
./scripts/verify.sh
./scripts/mutate-core.sh
./macos/EVMenuBarApp/build_menubar_app.sh
./packaging/macos/build_dmg.sh
```

## Bản phát hành gần đây

- [`v0.9.13`](https://github.com/npst6/EV/releases/tag/v0.9.13) (2026-12-24)
- [`v0.9.11`](https://github.com/npst6/EV/releases/tag/v0.9.11) (2026-12-24)
- [`v0.9.9`](https://github.com/npst6/EV/releases/tag/v0.9.9) (2026-12-24)
- [`v0.9.8`](https://github.com/npst6/EV/releases/tag/v0.9.8) (2026-12-24)
- [`v0.9.7`](https://github.com/npst6/EV/releases/tag/v0.9.7) (2026-12-24)

## Ủng hộ tác giả (Donate)

Nếu **EV** giúp bạn gõ tiếng Việt mượt hơn mỗi ngày, bạn có thể mời tác giả một ly cà phê để duy trì và phát triển dự án mã nguồn mở này:

- **Ngân hàng:** Cake by VPBank (Cake Bank)
- **Số tài khoản:** `0964401998`
- **Chủ tài khoản:** `NGUYEN PHUC SON TUNG`

<img src="https://img.vietqr.io/image/CAKE-0964401998-compact2.png?addInfo=Ung%20ho%20EV&accountName=NGUYEN%20PHUC%20SON%20TUNG" alt="VietQR Donate EV - Cake Bank 0964401998" width="220" />

## Bản quyền & Pháp lý

- [COPYRIGHT](docs/legal/COPYRIGHT) — Tuyên bố quyền tác giả đầy đủ (`Copyright © 2026 Nguyen Phuc Son Tung`)
- [LICENSE-MIT](LICENSE-MIT) / [LICENSE-APACHE](LICENSE-APACHE) — Giấy phép mã nguồn mở kép `MIT OR Apache-2.0`
- [NOTICE](docs/legal/NOTICE) · [AUTHORS.md](docs/legal/AUTHORS.md) · [CITATION.cff](docs/legal/CITATION.cff) · [SECURITY.md](.github/SECURITY.md)

<!-- Auto-generated by scripts/update-readme.py -->
