# Bảng việc của EnVi

Chỉ tệp này ghi việc cần làm. Mở phiên: đọc bảng, chọn việc trên cùng làm được trên máy đang ngồi. Xong việc: xóa dòng ở đây trong cùng commit; lỗi đã sửa ghi vào `LESSONS.md`, tính năng đã có xem `CHANGELOG.md` (tự sinh).

## Cần máy Windows thật

| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Gõ thử trong Word, Zalo và khởi động lại máy | Máy CI không có hai app này và không khởi động lại được | Gõ đúng câu mẫu, đăng nhập lại là EnVi tự chạy |
| Thử gợi ý tự điền không ảnh hưởng Google Docs/Notion (`CONTROL_EDIT`) | Thanh địa chỉ Chrome/Edge đã đạt trên máy CI Windows Server 26/12; Docs/Notion cần đăng nhập nên chưa thử | Gõ trong Docs/Notion không mất chữ, không nhân đôi |
| Nghe thử Cài đặt bằng Narrator và kéo sang màn hình 150% | Cây MSAA trên máy CI đã đúng (nút, nhận phím, tên kèm trạng thái); chưa nghe thật, chưa thử DPI kép | Narrator đọc đúng tên mục, kéo sang màn hình 150% sắc nét không vỡ |

## Điều khiển máy khác

| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Thử thật từng cặp: Safari, Chrome, Edge, app riêng × Mac, Windows | Mới có ca kiểm bằng cây giả và một tab Safari thật | Hai máy cùng bật tiếng Việt, gõ `tieengs vieetj` ra `tiếng việt` |

## Bản Mac

| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Thu quyền Trợ năng rồi cấp lại lúc app đang chạy | Chưa thử thật, có thể phải mở lại app | Gõ lại được mà không cần mở lại app |
| Bộ gõ đăng ký chính thức với macOS (InputMethodKit) làm đường thứ hai | Khóa bàn phím chặn mọi cách bắt phím hiện tại | Thử thật: app khác giữ khóa mà vẫn gõ được dấu; đổi cách cài nên cần anh Tùng duyệt |

## Linux

| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Gõ dồn dưới 30 ms qua IBus: dấu cách sau dấu phẩy đôi khi nhảy chỗ (cần anh Tùng chọn hướng) | Máy CI đo 26/12: bản 1.0.40 hỏng 2/20 lượt. Bộ gõ trả phím về ứng dụng nên `ibus-gtk` xếp lại hàng; thử cho bộ gõ tự chốt ký tự in được thì đạt 20/20, nhưng ứng dụng không còn thấy phím đó | Chọn hướng, rồi `scripts/dev/test-linux-ibus.sh` chạy thêm nhịp 5 và 30 ms đều đạt |

## Gõ trên web (đo bằng phím thật trên Mac, 26/12)

| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Trang nặng (mỗi lần nhập bận 60 ms) làm dấu cách nhảy chỗ | Gõ `Toois nay` ra `Tối. naymình.` | Câu mẫu đúng ở nhịp 60 ms/phím trên trang thử chậm |
| Gõ dồn 0–12 ms/phím đôi khi mất chữ cuối; ô gợi ý còn sai ở 30 ms | EnVi đọc phần bôi đen chậm hơn phím kế tiếp; phần mất chữ chưa rõ do đâu | Không sai ở 30 ms/phím, và có kết luận cho mức 0–12 ms |
| Gõ thử trên Gemini thật (không bấm gửi) | Chủ dự án báo còn lỗi, mới kiểm bằng trang thử | Gõ đúng bộ câu mẫu trong ô soạn của Gemini |

## Để sau

- Ký bằng tài khoản Apple Developer và chứng thư Windows để hết cảnh báo khi cài: cần chủ dự án trả phí.
- Bản ARM64 cho Windows và Linux; bộ cài cho Android và iOS.
- fcitx5 trên Linux.
