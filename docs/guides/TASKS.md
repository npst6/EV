# Bảng việc của EnVi

Chỉ tệp này ghi việc cần làm. Mở phiên: đọc bảng, chọn việc trên cùng làm được trên máy đang ngồi. Xong việc: xóa dòng ở đây trong cùng commit; lỗi đã sửa ghi vào `LESSONS.md`, tính năng đã có xem `CHANGELOG.md` (tự sinh).

## Cần máy Windows thật
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Gõ thử trong Word, Zalo và khởi động lại máy | Máy CI không có hai app này và không khởi động lại được | Gõ đúng câu mẫu, đăng nhập lại là EnVi tự chạy |
| Thanh địa chỉ tự gợi ý (chỉ bật tại `CONTROL_EDIT`) | Mac đã tự nhận, Windows còn bật tay và hiện áp cho cả trang web | Gõ `ddax` ra `đã` ở thanh địa chỉ Chrome/Edge mà không ảnh hưởng Google Docs/Notion |
| Thử cửa sổ Cài đặt mới bằng Narrator và kéo sang màn hình 150% | Cần gắn UIA + đổi `SetProcessDpiAwarenessContext(-4)` (`PER_MONITOR_AWARE_V2`) | Narrator đọc đúng tên mục, kéo sang màn hình 150% sắc nét không vỡ |

## Sửa nhược điểm từ kiểm toán phản biện (còn lại)
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Tách `win32_tray.rs` (~2.880 dòng) và `EnViMenuBarMain.swift` (~2.440 dòng) dưới 800 dòng | Vượt trần 800 dòng, khó bảo trì và đang là 2 `[FIND]` duy nhất của `autopilot.py` | Mỗi tệp dưới 800 dòng, hạ trần trong `scripts/check-layout.py` |
| Windows: bỏ `Shell_NotifyIconW` khỏi `ll_keyboard_proc`, tách `LAST_KB_HOOK_TICK`, bỏ PowerShell tải cập nhật (dùng `winhttp_get_https`), sửa `EnVi.iss` đăng ký tự chạy cho đúng user chuẩn, thêm `IDM_ELEVATE` vào menu khay | Tránh Windows cắt `WH_KEYBOARD_LL` khi Explorer khựng, tránh Defender chặn nhầm PowerShell, hỗ trợ app Admin | Cross-compile xanh, không còn `Shell_NotifyIconW` trong hook, không gọi `powershell.exe` khi cập nhật |
| macOS: cấm gọi AX/`AXIsProcessTrusted` trên `tapThread` realtime, đảm bảo 1 `tapThread` duy nhất khi `reconnectTap`, sửa `visibleLauncher()` không nhận nhầm màn hình phụ, sửa `SecretBox.key` không chết vĩnh viễn khi Keychain khóa | Tránh macOS cắt `CGEventTap` và tránh hạ cấp ghi bản rõ | `build_menubar_app.sh` + 7 bộ Swift test xanh |
| Linux: hỗ trợ nhận diện app trên GNOME/KDE Wayland (`kdotool` trước `xprop`), phím tắt chuyển V/E trên IBus, rollback `ev_updater.py`, kiểm kiến trúc `uname -m`, bỏ cờ ép `+sse4.2,+popcnt` ở `release.yml` | Tránh `SIGILL` trên CPU x86_64 cũ và hỗ trợ Wayland tốt hơn | `ev-settings --self-test` + `ev_updater.py --self-test` + CI xanh |
| Bộ lõi & Web: sửa `quick_typing` (`caks`, `F+A`, `banner`, `j+i`), `Composition` nhân đôi chữ sau Backspace, `seq` lệch thứ tự, bỏ cướp `Ctrl+Shift+Z` trong `AltZ`, sửa `docs/index.html` WASM playground khi gõ dấu câu/emoji & xóa CSS trùng | Đóng hết lỗi cạnh trên cả desktop, mobile và web demo | Thêm regression test Red-Before-Fix, 100% `verify.sh` + `mutate-core.sh` xanh |
| CI & Phát hành: kiểm chữ ký Ed25519 ngay trong `install-*.sh/.ps1`, thêm Linux assets vào `REQUIRED` của `sign-release.py`, thêm 7 bộ Swift test + `ev_updater.py --self-test` vào `ci.yml`, đổi `auto-corpus` sang mở PR | Khép kín chuỗi cung ứng và loại điểm mù CI | Toàn bộ workflow CI xanh |

## Điều khiển máy khác
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Thử thật từng cặp: Safari, Chrome, Edge, app riêng × Mac, Windows | Mới có ca kiểm bằng cây giả và một tab Safari thật | Hai máy cùng bật tiếng Việt, gõ `tieengs vieetj` ra `tiếng việt` |
| Linux đọc địa chỉ trang bằng AT-SPI | Mới nhận theo tên cửa sổ | Phiên từ xa có tên tab bất kỳ vẫn nhường |

## Bản Mac
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Thu quyền Trợ năng rồi cấp lại lúc app đang chạy | Chưa thử thật, có thể phải mở lại app | Gõ lại được mà không cần mở lại app |
| Bộ gõ đăng ký chính thức với macOS (InputMethodKit) làm đường thứ hai | Khóa bàn phím chặn mọi cách bắt phím hiện tại | Thử thật: app khác giữ khóa mà vẫn gõ được dấu; đổi cách cài nên cần anh Tùng duyệt |

## Phát hành
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Thử trọn vòng tự cập nhật từ 1.0.36 lên bản kế tiếp | Chưa có bản mới hơn để thử | Mac và Windows tự lên bản mới khi máy rảnh, không hiện hộp thoại |

## Để sau
- Ký bằng tài khoản Apple Developer và chứng thư Windows để hết cảnh báo khi cài: cần chủ dự án trả phí.
- Bản ARM64 cho Windows và Linux; bộ cài cho Android và iOS.
- fcitx5 trên Linux.

## Bộ lõi
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Click vào giữa từ cũ rồi sửa dấu trên Windows, Linux | Bản Mac đã đọc lại chữ trước con trỏ, hai bản kia chưa | Đọc được qua UI Automation / AT-SPI, bỏ ô mật khẩu |
| Tự đối chiếu chữ trên màn hình với chữ EnVi định gõ | Bắt lỗi mà không cần người dùng báo | Chỉ so trong RAM, chỉ ghi loại lỗi, giờ, tên app; không ghi chữ nào |
