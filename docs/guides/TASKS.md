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
| Bộ gõ đăng ký chính thức với macOS (InputMethodKit) làm đường thứ hai | Khung `macos/EnViIMK/` đã dựng được trên CI; chưa thử thật trên máy Mac khi app khác giữ khóa bàn phím | Thử thật trên máy Mac: app khác giữ khóa mà vẫn gõ được dấu |

## Gõ trên web (đo bằng phím thật trên Mac, 26/12)

| Việc | Vì sao | Coi là xong khi |
|---|---|---|
| Trang nặng (mỗi lần nhập bận 60 ms) làm dấu cách nhảy chỗ | Đã đổi sang `kVK_Space (0x31)` khi chèn dấu cách trong `EnViEventTap.swift`; cần đo lại trên máy Mac thật | Câu mẫu đúng ở nhịp 60 ms/phím trên trang thử chậm |
| Gõ dồn 0–12 ms/phím đôi khi mất chữ cuối; ô gợi ý còn sai ở 30 ms | Đã rút nhịp dò gợi ý sang `[4, 12, 25]` ms; cần đo lại trên máy Mac thật ở 30 ms và 0–12 ms | Không sai ở 30 ms/phím, và có kết luận cho mức 0–12 ms |
| Gõ thử trên Gemini thật (không bấm gửi) | Chủ dự án báo còn lỗi, mới kiểm bằng trang thử | Gõ đúng bộ câu mẫu trong ô soạn của Gemini |

## Để sau

- Nạp secret tài khoản Apple Developer (`APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_SPECIFIC_PASSWORD`) và SignPath Windows (`SIGNPATH_API_TOKEN`, `SIGNPATH_ORG_ID`) để tự kích hoạt ký OS trong `release.yml`.
- Hoàn thiện bộ cài `.apk` Android / ứng dụng iOS App Store (hiện CI đã kiểm biên dịch `adapter-mobile` cho `aarch64-linux-android`).
- Đóng gói hoàn chỉnh addon C++ `fcitx5` (hiện đã có cầu nối `packaging/linux/fcitx5/` dùng chung `ev-ime-daemon` + self-test).
