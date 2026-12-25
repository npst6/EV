# Bảng việc của EnVi

Chỉ tệp này ghi việc cần làm. Mở phiên: đọc bảng, chọn việc trên cùng làm được trên máy đang ngồi. Xong việc: xóa dòng ở đây trong cùng commit; lỗi đã sửa ghi vào `LESSONS.md`, tính năng đã có xem `CHANGELOG.md` (tự sinh).

## Cần máy Windows thật
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Gõ thử trong Word, Zalo và khởi động lại máy | Máy CI không có hai app này và không khởi động lại được | Gõ đúng câu mẫu, đăng nhập lại là EnVi tự chạy |
| Thử thanh địa chỉ tự gợi ý (`CONTROL_EDIT`, đã cài xong mã UIA) trên Chrome/Edge thật | Cần xác nhận trực tiếp trên Windows thật (`UNVERIFIED_ON_HOST`) | Gõ `ddax` ra `đã` ở thanh địa chỉ Chrome/Edge mà không ảnh hưởng Google Docs/Notion |
| Thử cửa sổ Cài đặt mới bằng Narrator và kéo sang màn hình 150% | Đã bật `PER_MONITOR_AWARE_V2 (-4)`, cần kiểm trực tiếp trên màn hình DPI kép & Narrator | Narrator đọc đúng tên mục, kéo sang màn hình 150% sắc nét không vỡ |

## Điều khiển máy khác
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Thử thật từng cặp: Safari, Chrome, Edge, app riêng × Mac, Windows | Mới có ca kiểm bằng cây giả và một tab Safari thật | Hai máy cùng bật tiếng Việt, gõ `tieengs vieetj` ra `tiếng việt` |

## Bản Mac
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Thu quyền Trợ năng rồi cấp lại lúc app đang chạy | Chưa thử thật, có thể phải mở lại app | Gõ lại được mà không cần mở lại app |
| Bộ gõ đăng ký chính thức với macOS (InputMethodKit) làm đường thứ hai | Khóa bàn phím chặn mọi cách bắt phím hiện tại | Thử thật: app khác giữ khóa mà vẫn gõ được dấu; đổi cách cài nên cần anh Tùng duyệt |

## Phát hành
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Thử trọn vòng tự cập nhật từ bản cũ lên bản mới hơn | Cần xác nhận thực tế sau khi phát hành bản mới | Mac và Windows tự lên bản mới khi máy rảnh, không hiện hộp thoại |

## Để sau
- Ký bằng tài khoản Apple Developer và chứng thư Windows để hết cảnh báo khi cài: cần chủ dự án trả phí.
- Bản ARM64 cho Windows và Linux; bộ cài cho Android và iOS.
- fcitx5 trên Linux.

## Bộ lõi
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Click vào giữa từ cũ rồi sửa dấu trên Windows, Linux | Bản Mac đã đọc lại chữ trước con trỏ, hai bản kia chưa | Đọc được qua UI Automation / AT-SPI, bỏ ô mật khẩu |
| Tự đối chiếu chữ trên màn hình với chữ EnVi định gõ | Bắt lỗi mà không cần người dùng báo | Chỉ so trong RAM, chỉ ghi loại lỗi, giờ, tên app; không ghi chữ nào |
