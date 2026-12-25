<div align="center">

<img src="docs/favicon.png" alt="EnVi Logo" width="84" height="84" />

# EnVi

**Bộ gõ Tiếng Việt đa nền tảng viết bằng Rust — Siêu nhẹ, siêu nhanh, 100% Offline.**

[![CI](https://github.com/npst6/EnVi/actions/workflows/ci.yml/badge.svg)](https://github.com/npst6/EnVi/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/npst6/EnVi?display_name=tag&color=007AFF)](https://github.com/npst6/EnVi/releases/latest)
[![License](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-34C759.svg)](docs/legal/COPYRIGHT)
[![Website](https://img.shields.io/badge/Try%20Live-WebAssembly-111111.svg)](https://npst6.github.io/EnVi/)

[Tải bản mới nhất `v1.0.34`](https://github.com/npst6/EnVi/releases/latest) · [Gõ thử trực tiếp (WASM)](https://npst6.github.io/EnVi/) · [Quy tắc & Autopilot](docs/guides/AUTOPILOT.md) · [Báo cáo bảo mật](.github/SECURITY.md)

</div>

---

## Cài đặt nhanh (1 lệnh · Xác thực SHA-256)

| Nền tảng | Lệnh cài đặt tự động | Tải trực tiếp |
|---|---|---|
| **macOS** *(Universal Apple Silicon + Intel)* | `curl -fsSL https://raw.githubusercontent.com/npst6/EnVi/main/scripts/install-macos.sh \| bash` | [EnVi-macos-arm64.dmg](https://github.com/npst6/EnVi/releases/latest/download/EnVi-macos-arm64.dmg) |
| **Windows** *(Universal 64-bit + 32-bit)* | `irm https://raw.githubusercontent.com/npst6/EnVi/main/scripts/install-windows.ps1 \| iex` | [EnVi-Setup.exe](https://github.com/npst6/EnVi/releases/latest/download/EnVi-Setup.exe) |
| **Linux** *(x86_64 · IBus X11/Wayland)* | `curl -fsSL https://raw.githubusercontent.com/npst6/EnVi/main/scripts/install-linux.sh \| bash` | [EnVi-linux-x86_64.deb](https://github.com/npst6/EnVi/releases/latest/download/EnVi-linux-x86_64.deb) |

> **macOS:** Tự cài vào `/Applications/EnVi.app`, chạy im lặng trên thanh menu (`V / E`) và tự khởi động lại cùng máy.  
> **Windows:** Cài đặt 1 chạm (0 nút Next), tự tạo lối tắt Start Menu/Desktop, tự chạy quyền Admin & khởi động cùng Windows dưới System Tray.

---

## Điểm nổi bật

| Hạng mục | Chi tiết |
|---|---|
| **Gõ chuẩn xác & thông minh** | Telex mở rộng (`w`/`]`→`ư`, `[`→`ơ`, hoàn tác `ww`/`aaa`/`ddd`…), VNI, VIQR · đặt dấu kiểu mới (`hoà/khoẻ/thuý`) & kiểu cũ · từ điển `O(1)` Bloom Filter (**197.394 từ**, chỉ ~251 KiB) · Smart Restore tự bảo toàn tiếng Anh, URL, CLI/code (`--flag`, `$VAR`). |
| **Điều khiển từ xa mượt mà (4 OS)** | Tự động nhận diện & nhường (`PassThrough` 0ms) khi điều khiển máy khác qua **Chrome Remote Desktop, RustDesk, AnyDesk, TeamViewer, RDP, noVNC, Guacamole, Parsec** trên macOS, Windows, Linux và Android. |
| **Siêu nhẹ & độ trễ cực thấp** | Lõi Rust `p99 < 50 µs/phím`, thích ứng phần cứng (`HardwareTuning`), chống giật phím giữ trong game (`WASD`), trần 50ms AX IPC chống treo khi trình duyệt đứng. |
| **Bảo mật & Riêng tư tuyệt đối** | **100% Offline** (0 thư viện mạng, 0 telemetry), tự nhường ở ô mật khẩu (trên Windows chưa nhận được ô mật khẩu trong trình duyệt), gõ tắt được mã hóa trên macOS, sao lưu nguyên tử `config.json.bak` (`0600`), nhật ký chẩn đoán `RedactedRingBuffer` che toàn bộ ký tự. |
| **Giao diện & Công cụ** | Giao diện tối giản, trong suốt hiện đại (Sáng/Tối tự theo hệ thống, song ngữ Việt/Anh), Gõ tắt (Macro), loại trừ theo ứng dụng, chuyển mã Clipboard **Unicode ↔ TCVN3 ↔ VNI**. |

---

## Phím tắt mặc định

| Thao tác | macOS | Windows |
|---|---|---|
| Đổi Tiếng Việt `[V]` ↔ Tiếng Anh `[E]` | `Option + Z` *(tùy chỉnh được)* | `Alt + Z` |
| Khôi phục từ gốc tiếng Anh (`RevertRaw`) | `Ctrl + Option + Z` | `Ctrl + Alt + Z` |
| Xả bộ đệm tức thì (`Panic Reset`) | `Ctrl + Option + Esc` | `Ctrl + Alt + Esc` |

---

<details>
<summary><strong>Kiến trúc Workspace (9 crates) & Build từ mã nguồn</strong></summary>

### Các crate trong Workspace

| Crate | Vai trò |
|---|---|
| `ime-protocol` | Giao thức chuẩn hóa sự kiện phím, `focus_epoch`, `CommitMode`, `LayoutConfig` |
| `core-ime` | Lõi bộ gõ tiếng Việt zero-dep (Telex/VNI/VIQR, Snapshot Undo, Smart Restore, chuyển mã) |
| `envi-runtime` | Workspace crate `crates/envi-runtime` |
| `diag-harness` | Bộ mô phỏng replay lag 50–400ms, mất focus, race condition & xuất log ẩn danh |
| `adapter-mac` | Adapter macOS (CGEventTap / IMK, `IsSecureEventInputEnabled`, C-ABI an toàn) |
| `adapter-win` | Adapter Windows (TSF / Win32, chống UIPI, RDP SafeCommit, Clipboard guard) |
| `adapter-linux` | Adapter Linux (IBus / fcitx5 cho X11 & Wayland + `ev-ime-daemon`) |
| `adapter-mobile` | Adapter iOS / Android (trần RAM cứng 256 KiB, không đòi Full Access) |
| `envi-wasm` | Biên dịch lõi Rust sang WebAssembly cho bản gõ thử trực tiếp 100% offline |

### Kiểm chứng & Tự động hóa

```bash
python3 scripts/autopilot.py --fix          # Tự chữa lành + 14 lá chắn + 10 cổng verify
./scripts/verify.sh                         # Kiểm tra 10 cổng CI cục bộ
./scripts/mutate-core.sh                    # Kiểm thử đột biến lõi IME
./macos/EnViMenuBarApp/build_menubar_app.sh   # Build EnVi.app trên macOS
```

</details>

## Bản phát hành gần đây

- [`v1.0.33`](https://github.com/npst6/EnVi/releases/tag/v1.0.33) (2026-12-24)
- [`v1.0.32`](https://github.com/npst6/EnVi/releases/tag/v1.0.32) (2026-12-24)
- [`v1.0.31`](https://github.com/npst6/EnVi/releases/tag/v1.0.31) (2026-12-24)
- [`v1.0.30`](https://github.com/npst6/EnVi/releases/tag/v1.0.30) (2026-12-24)
- [`v1.0.29`](https://github.com/npst6/EnVi/releases/tag/v1.0.29) (2026-12-24)

---

<div align="center">

Phát triển bởi **[Nguyen Phuc Son Tung](docs/legal/AUTHORS.md)** (`npst66@gmail.com`)  
Copyright © 2026 · Giấy phép nguồn mở kép **[MIT](LICENSE-MIT)** OR **[Apache-2.0](LICENSE-APACHE)** · [COPYRIGHT](docs/legal/COPYRIGHT) · [NOTICE](docs/legal/NOTICE) · [CITATION](docs/legal/CITATION.cff)

</div>

<!-- Auto-generated by scripts/update-readme.py -->
