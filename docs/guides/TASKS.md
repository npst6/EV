# Bảng việc của EnVi

Chỉ tệp này ghi việc cần làm. Mở phiên: đọc bảng, chọn việc trên cùng làm được trên máy đang ngồi. Xong việc: xóa dòng ở đây trong cùng commit; lỗi đã sửa ghi vào `LESSONS.md`, tính năng đã có xem `CHANGELOG.md` (tự sinh).

## Cần máy Windows thật
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Gõ thử trong Word, Zalo và khởi động lại máy | Máy CI không có hai app này và không khởi động lại được | Gõ đúng câu mẫu, đăng nhập lại là EnVi tự chạy |
| Thanh địa chỉ tự gợi ý | Mac đã tự nhận, Windows còn phải bật tay | Gõ `ddax` ra `đã` ở thanh địa chỉ Chrome, Edge |
| Dựng lại cửa sổ Cài đặt theo bố cục Mac | Đang là thiết kế khác hẳn: thẻ trên đầu, chỉ tiếng Việt, không chọn được Sáng / Tối, thiếu trang Thông tin | Đủ 5 trang, Việt / Anh, Sáng / Tối; CI chụp ảnh và đã xem từng ảnh |

## Dễ đọc, dễ bảo trì
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Tách `win32_tray.rs` theo việc: hook, khay, cập nhật, clipboard | Khoảng 2.900 dòng, khó tìm và khó sửa | Mỗi tệp dưới 800 dòng, hành vi không đổi |
| Tách `win32_settings.rs`: vẽ, trạng thái, sự kiện | Khoảng 2.600 dòng | Như trên |
| Tách `EnViMenuBarMain.swift`: cấu hình, bắt phím, menu, cập nhật | Khoảng 2.400 dòng | Như trên |
| Tách `engine.rs` và `envi-runtime/src/lib.rs` | Trên 1.200 dòng mỗi tệp | Như trên, kiểm đột biến vẫn đạt |

Tách từng tệp một, mỗi tệp một commit, không kèm đổi hành vi. Xong tệp nào thì hạ trần của tệp đó trong `scripts/check-layout.py`.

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

## Bản Linux
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Mã hóa gõ tắt trên đĩa | Mới chỉ khóa quyền tệp (0600), chưa mã hóa như Mac, Windows | Tệp không lộ chữ, không hiện hộp thoại |
| Cửa sổ Cài đặt cùng kiểu với Mac, Windows | Còn giao diện cũ | Có ảnh sáng, tối đã xem |

## Để sau
- Ký bằng tài khoản Apple Developer và chứng thư Windows để hết cảnh báo khi cài: cần chủ dự án trả phí.
- Bản ARM64 cho Windows và Linux; bộ cài cho Android và iOS.
- fcitx5 trên Linux.

## Bộ lõi
| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Bấm `z` xóa dấu rồi gõ tiếp từ tiếng Anh | `ermz` hiện "em", gõ `ail` thành "ermzail" | Ra "email", mà `quartz` vẫn đúng |
| Click vào giữa từ cũ rồi sửa dấu trên Windows, Linux | Bản Mac đã đọc lại chữ trước con trỏ, hai bản kia chưa | Đọc được qua UI Automation / AT-SPI, bỏ ô mật khẩu |
| Tự đối chiếu chữ trên màn hình với chữ EnVi định gõ | Bắt lỗi mà không cần người dùng báo | Chỉ so trong RAM, chỉ ghi loại lỗi, giờ, tên app; không ghi chữ nào |
