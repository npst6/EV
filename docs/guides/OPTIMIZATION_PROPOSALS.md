# EV Autopilot — Báo cáo Tự động hóa & Đề xuất Nâng cấp (`v1.0.25`)

*Tự động sinh ngày 2026-12-24 bởi `scripts/autopilot.py` (tuân thủ `docs/guides/AUTOPILOT.md`).*

## 1. Chỉ số Sức khỏe Hệ thống
| Chỉ số | Giá trị đo thực tế | Ngưỡng chuẩn |
|---|---|---|
| Phiên bản hiện tại | `v1.0.25` | Đồng bộ 11 tệp |
| Lá chắn tình huống xấu (Adversarial Shields) | **14/14 PASS** | 14/14 (100%) |
| Số bài học chống tái diễn (`docs/LESSONS.md`) | `37` bài học | Tăng dần, 0 tái diễn |
| Số tệp nguồn Rust (`crates/`) | `40` tệp | 0 `unwrap`/`panic` |
| Dung lượng từ điển nhị phân (`en + vn`) | `51.2 KiB` | ≤ 300 KiB |
| Dung lượng lõi WebAssembly (`docs/ev_wasm.wasm`) | `124.7 KiB` | ≤ 450 KiB |

## 2. Hành động Tự chữa lành vừa thực hiện
- Tự đồng bộ phiên bản `v1.0.25` & URL trên 15 manifest đa nền tảng
- Đã chuẩn hóa định dạng Rust (`cargo fmt --all`)
- Đã đồng bộ `README.md` & `docs/legal/CITATION.cff`
- Đã sinh tự động `CHANGELOG.md` từ Git tags

## 3. Phát hiện Bất thường (Tự động rà soát)
- **[TỆP DÀI]** `crates/adapter-win/src/win32_settings.rs` có 2045 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.
- **[TỆP DÀI]** `crates/adapter-win/src/win32_tray.rs` có 2392 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.
- **[TỆP DÀI]** `macos/EVMenuBarApp/Sources/EVMenuBarMain.swift` có 1767 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.
- **[TỆP DÀI]** `macos/EVMenuBarApp/Sources/PreferencesWindow.swift` có 1439 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.

## 4. Bảng kiểm 14 Lá chắn Tình huống Xấu (Đa nền tảng)
| Trạng thái | Lá chắn | Vị trí |
|---|---|---|
| PASS | macOS AX 50ms Freeze Shield | `macos/EVMenuBarApp/Sources/EVMenuBarMain.swift` |
| PASS | macOS Chrome Remote Desktop URL Shield | `macos/EVMenuBarApp/Sources/EVMenuBarMain.swift` |
| PASS | macOS RustDesk Bundle Shield | `crates/adapter-mac/src/imk_controller.rs` |
| PASS | macOS Game Auto-Repeat Shield | `macos/EVMenuBarApp/Sources/EVMenuBarMain.swift` |
| PASS | macOS Config Atomic Backup Shield | `macos/EVMenuBarApp/Sources/EVMenuBarMain.swift` |
| PASS | macOS Clipboard Privacy Shield | `macos/EVMenuBarApp/Sources/EVMenuBarMain.swift` |
| PASS | Chromium ConcealedType Anti-Regression | `macos/EVMenuBarApp/Sources/EVMenuBarMain.swift` |
| PASS | macOS Quiet Menu-Bar Startup | `macos/EVMenuBarApp/Sources/EVMenuBarMain.swift` |
| PASS | Windows Browser Remote Title Shield | `crates/adapter-win/src/win32_tray.rs` |
| PASS | Windows Password Window Class Shield | `crates/adapter-win/src/win32_tray.rs` |
| PASS | Windows Installer Zero Unverified Fallback | `scripts/install-windows.ps1` |
| PASS | Linux Remote Desktop Probe Shield | `packaging/linux/ibus-engine-ev` |
| PASS | Android Remote Desktop Anti-Conflict | `packaging/android/EVInputMethodService.kt` |
| PASS | macOS Universal Binary Release | `.github/workflows/release.yml` |

## 5. Lộ trình Đề xuất Nâng cấp Tiếp theo (Ưu tiên theo Tác động)
1. **[Bảo mật & Phân phối]** Bổ sung Apple Developer ID Notarization & Windows Authenticode vào `.github/workflows/release.yml` để bỏ cảnh báo Gatekeeper/SmartScreen và giữ quyền Accessibility bền vững khi cập nhật.
2. **[Windows Native UX]** Nối trực tiếp `EvTsfDll.cpp` (TSF COM) vào `adapter-win` FFI để hỗ trợ gạch chân preedit gốc và tự vượt UIPI mà không cần chạy quyền Admin; cửa sổ Cài đặt Win32 gốc đã có Gõ tắt, App loại trừ và Tên máy từ xa (giữ đồng bộ với macOS). Giao diện quản lý Macro & Bypass Apps tương đương macOS.
3. **[Linux Wayland & fcitx5]** Bổ sung bridge `fcitx5` dùng chung `ev-ime-daemon` và tối ưu probe cửa sổ X11 bằng thư viện nhẹ thay vì fork `xprop`.
4. **[Đa kiến trúc ARM64]** Thêm target phát hành `aarch64-pc-windows-msvc` (Surface Snapdragon X) và `aarch64-unknown-linux-gnu` (Raspberry Pi / Linux ARM).
5. **[Mobile Hoàn chỉnh]** Dựng bộ build CI xuất `.apk` (Android với tầng số/ký tự đặc biệt) và `.ipa` (iOS Keyboard Extension).
