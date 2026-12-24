# EV Autopilot — Báo cáo Tự động hóa & Đề xuất Nâng cấp (`v1.0.34`)

*Tự động sinh ngày 2026-12-24 bởi `scripts/autopilot.py` (tuân thủ `docs/guides/AUTOPILOT.md`).*

## 1. Chỉ số Sức khỏe Hệ thống
| Chỉ số | Giá trị đo thực tế | Ngưỡng chuẩn |
|---|---|---|
| Phiên bản hiện tại | `v1.0.34` | Đồng bộ 11 tệp |
| Lá chắn tình huống xấu (Adversarial Shields) | **14/14 PASS** | 14/14 (100%) |
| Số bài học chống tái diễn (`docs/LESSONS.md`) | `41` bài học | Tăng dần, 0 tái diễn |
| Số tệp nguồn Rust (`crates/`) | `41` tệp | 0 `unwrap`/`panic` |
| Dung lượng từ điển nhị phân (`en + vn`) | `51.2 KiB` | ≤ 300 KiB |
| Dung lượng lõi WebAssembly (`docs/ev_wasm.wasm`) | `124.7 KiB` | ≤ 450 KiB |

## 2. Hành động Tự chữa lành vừa thực hiện
- Tự đồng bộ phiên bản `v1.0.34` & URL trên 15 manifest đa nền tảng
- Đã chuẩn hóa định dạng Rust (`cargo fmt --all`)
- Đã đồng bộ `README.md` & `docs/legal/CITATION.cff`
- Đã sinh tự động `CHANGELOG.md` từ Git tags

## 3. Phát hiện Bất thường (Tự động rà soát)
- **[TỆP DÀI]** `crates/adapter-win/src/win32_settings.rs` có 2521 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.
- **[TỆP DÀI]** `crates/adapter-win/src/win32_tray.rs` có 2493 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.
- **[TỆP DÀI]** `macos/EVMenuBarApp/Sources/EVMenuBarMain.swift` có 1874 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.
- **[TỆP DÀI]** `macos/EVMenuBarApp/Sources/PreferencesWindow.swift` có 1453 dòng (>1400) — nên tách nhỏ module để dễ bảo trì.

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

## Học từ các bộ gõ tương tự (khảo sát 25/12/2026)

Chỉ học ý tưởng, không chép mã (khác giấy phép). Mỗi mục chỉ đánh dấu xong khi có ca kiểm hoặc đã thử trên máy thật.

| Việc | Trạng thái | Cách đo / còn vướng |
|---|---|---|
| Cài lại bộ bắt phím khi Windows lặng lẽ gỡ | Đã viết, có ca kiểm phần quyết định | Chưa thử trên Windows thật |
| Không mất phím khi chèn chữ thất bại | Đã viết, có ca kiểm phần quyết định | Chưa thử trên Windows thật |
| Loại trừ app, khôi phục từ tiếng Anh, gõ tắt | Đã có | |
| Không mất chữ trong cửa sổ dòng lệnh, công cụ AI | Chưa làm | Cần tái hiện trên máy thật trước khi sửa |
| Không xóa nhầm ở thanh địa chỉ, bảng tính | Chưa kiểm | Cần ca gõ tự động trên app thật, đo số ký tự sai / 1.000 từ |
| Gõ không gạch chân + ổn định trên Wayland | Chưa kiểm | Cần máy Linux |
| Ký số, công chứng bản cài | Chưa làm | Cần tài khoản nhà phát triển trả phí của chủ dự án |
| Tự cập nhật: hỏi trước khi cài, kiểm chữ ký | Đã làm (25/12) | Ed25519, khóa giữ ngoài GitHub. UNVERIFIED_ON_HOST: chưa chạy một lượt cập nhật thật trên Windows / macOS |
| Bản điện thoại | Chưa kiểm chứng | Ưu tiên sau khi máy tính ổn định |

## Còn tồn sau lượt đối chiếu tiêu chuẩn (25/12/2026)

Lượt này không phủ mọi mục; mục X (Linux, di động) và ma trận ứng dụng A01-A14 chưa soi.

| Mức | Việc | Vì sao chưa làm |
|---|---|---|
| P0 | Ô mật khẩu trong trình duyệt, WPF, UWP không được nhận ra (Windows); ô mật khẩu tự vẽ (Mac) | Cần UIA/AX chạy ngoài hook và máy thật |
| P1 | Cài lần đầu bằng `curl \| bash` / `irm \| iex` và script Linux vẫn chỉ so SHA-256 | Chữ ký mới chỉ bảo vệ đường cập nhật trong app |
| P1 | SafeCommit mất phần đang gõ khi click hoặc đổi cửa sổ (chế độ tùy chọn) | Cần thiết kế lại thời điểm gửi |
| P1 | Hook chung luồng với cửa sổ cài đặt, ghi tệp, chuyển mã | Đổi kiến trúc luồng |
| P1 | Không nhận ra cửa sổ quyền cao (UIPI) | Cần máy Windows |
| P2 | DLL cạnh tệp chạy ở bản zip; cầu chì chống lặp crash; khóa phiên bản khi build phát hành; xóa trắng bản tạm trong RAM; khóa cho danh sách tiêu đề remote (Mac) | Chưa làm |
| P2 | tineegs; từ Anh trùng âm Việt (war, of, if, reset) | Nhập nhằng, đổi là phá người gõ tiếng Việt |
