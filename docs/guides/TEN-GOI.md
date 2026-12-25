# Tên gọi EnVi

Chốt 25/12/2026: mọi chỗ người dùng nhìn thấy và mọi tên trong mã đều là **EnVi**.

## Giữ tên cũ có chủ đích

Đổi những mục này thì người đang dùng mất quyền, mất cài đặt hoặc chạy hai bản cùng lúc.

| Mục | Vì sao giữ |
|---|---|
| Mã app macOS `io.github.npst6.EV` | Quyền Trợ năng gắn với mã này; đổi là phải cấp lại |
| Mã Android / iOS `io.github.npst6.ev` | Đổi là thành app khác, không cập nhật đè được |
| Thư mục cấu hình `EV` (Mac, Windows), `~/.config/ev` (Linux) | Chứa cài đặt và gõ tắt |
| Chứng chỉ ký `EV Local Dev` | macOS nhận ra app qua chữ ký |
| `AppId` bộ cài, mutex, `EVTrayWindowClass` trên Windows | Bản mới phải nhận ra bản cũ đang chạy |
| Tên tệp Linux `ev-ime`, `ibus-engine-ev`, `ev-telex` | IBus lưu tên bộ gõ trong cài đặt người dùng |
| Lệnh dọn `VnKey`, `EV.app`, `EV.exe` | Dùng để gỡ bản cũ |
| `VnKey-Setup.exe` trong bản phát hành | Bản Windows cũ chỉ tìm tệp này để tự cập nhật |
| CHANGELOG, LESSONS | Lịch sử |
