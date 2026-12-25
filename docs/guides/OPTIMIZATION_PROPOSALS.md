# EnVi Autopilot — Báo cáo Tự động hóa & Đề xuất Nâng cấp (`v1.0.35`)

*Tự động sinh ngày 2026-12-25 bởi `scripts/autopilot.py` (tuân thủ `docs/guides/AUTOPILOT.md`).*

## 1. Chỉ số Sức khỏe Hệ thống
| Chỉ số | Giá trị đo thực tế | Ngưỡng chuẩn |
|---|---|---|
| Phiên bản hiện tại | `v1.0.35` | Đồng bộ 11 tệp |
| Lá chắn tình huống xấu (Adversarial Shields) | **14/14 PASS** | 14/14 (100%) |
| Số bài học chống tái diễn (`docs/guides/LESSONS.md`) | `75` bài học | Tăng dần, 0 tái diễn |
| Số tệp nguồn Rust (`crates/`) | `49` tệp | 0 `unwrap`/`panic` |
| Dung lượng từ điển nhị phân (`en + vn`) | `51.2 KiB` | ≤ 300 KiB |
| Dung lượng lõi WebAssembly (`docs/envi_wasm.wasm`) | `144.4 KiB` | ≤ 450 KiB |

## 2. Hành động Tự chữa lành vừa thực hiện
- Tự đồng bộ phiên bản `v1.0.35` & URL trên 15 manifest đa nền tảng
- Đã chuẩn hóa định dạng Rust (`cargo fmt --all`)
- Đã đồng bộ `README.md` & `docs/legal/CITATION.cff`
- Đã sinh tự động `CHANGELOG.md` từ Git tags

## 3. Phát hiện Bất thường (Tự động rà soát)
- **[TỆP DÀI]** `crates/core-ime/src/engine.rs` có 1573 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.
- **[TỆP DÀI]** `crates/adapter-win/src/win32_settings.rs` có 2611 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.
- **[TỆP DÀI]** `crates/adapter-win/src/win32_tray.rs` có 2836 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.
- **[TỆP DÀI]** `macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift` có 2418 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.
- **[TỆP DÀI]** `macos/EnViMenuBarApp/Sources/PreferencesWindow.swift` có 1439 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.

## 4. Bảng kiểm 14 Lá chắn Tình huống Xấu (Đa nền tảng)
| Trạng thái | Lá chắn | Vị trí |
|---|---|---|
| PASS | macOS AX 50ms Freeze Shield | `macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift` |
| PASS | macOS Chrome Remote Desktop URL Shield | `macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift` |
| PASS | macOS RustDesk Bundle Shield | `crates/adapter-mac/src/imk_controller.rs` |
| PASS | macOS Game Auto-Repeat Shield | `macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift` |
| PASS | macOS Config Atomic Backup Shield | `macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift` |
| PASS | macOS Clipboard Privacy Shield | `macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift` |
| PASS | Chromium ConcealedType Anti-Regression | `macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift` |
| PASS | macOS Quiet Menu-Bar Startup | `macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift` |
| PASS | Windows Browser Remote Title Shield | `crates/adapter-win/src/win32_tray.rs` |
| PASS | Windows Password Window Class Shield | `crates/adapter-win/src/win32_tray.rs` |
| PASS | Windows Installer Zero Unverified Fallback | `scripts/install-windows.ps1` |
| PASS | Linux Remote Desktop Probe Shield | `packaging/linux/ibus-engine-ev` |
| PASS | Android Remote Desktop Anti-Conflict | `packaging/android/EnViInputMethodService.kt` |
| PASS | macOS Universal Binary Release | `.github/workflows/release.yml` |

## 5. Việc cần làm
Xem `docs/guides/TASKS.md` (bảng việc duy nhất).
