# Bàn giao cho Antigravity chạy trên máy Windows thật (26/12/2026)

Dán nguyên tệp này vào phiên mới. Làm trọn các việc dưới đây, xong thì xóa tệp này trong cùng PR cuối.

## Quy tắc

- Gọi chủ dự án là **anh Tùng**, xưng **em**. Trả lời, commit và comment trong code bằng tiếng Việt, ngắn gọn (mỗi lần báo không quá 10 dòng).
- Lấy mã: kéo mới nhất nhánh `main` của kho `npst6/EnVi`. Đọc `AGENTS.md`, `docs/guides/TASKS.md`, `docs/guides/LESSONS.md`, `docs/guides/GIAO-DIEN.md`.
- Sửa lỗi: viết ca kiểm đỏ trước, sửa gốc, thêm dòng `LESSONS.md` và chốt trong `scripts/check-lessons-guard.py`. Không để cảnh báo (`clippy -D warnings`).
- Làm trên nhánh riêng, mở PR, CI xanh thì gộp. **Không tự phát hành**, không đọc khóa ký, không đụng dự án khác, không thêm mạng hay telemetry vào Rust.
- Chỉ báo "đã sửa" khi có ca kiểm hoặc số đo. Việc chưa thử trên máy thật phải ghi `UNVERIFIED_ON_HOST`.

## Trạng thái

- Bản đang sống: **v1.0.41**, đủ 10 tệp cài, đã ký.
- Trên máy CI Windows đã đạt: gõ phím thật, cài đặt, tự khởi động, tự cập nhật bản cài, thanh địa chỉ Chrome/Edge, cây MSAA của cửa sổ Cài đặt.
- Bản portable 1.0.40 trở xuống không tự cập nhật được (đã sửa ở 1.0.41, phải tải tay một lần).

## Việc cần làm, theo thứ tự

1. **Gõ phím thật trên web** (chủ dự án báo gõ còn nhiều lỗi, không bắt anh ấy nhớ ví dụ). Tự gõ bằng `SendInput` vào: ô nhập, ô nhiều dòng, ô soạn thảo, trang tự vẽ lại, trang bận 60 ms mỗi lần nhập, ô gợi ý tự điền, Gemini thật (không bấm gửi). Nhịp 60, 30, 12 ms/phím.
2. **Ô gợi ý tự điền trong trang:** trên Mac từng ra `dđã`, `nguười` (PR #51). Kiểm Windows cả khi bật và tắt công tắc sửa gợi ý trình duyệt; mặc định đang tắt.
3. **App thật:** Word, Excel, Zalo, ô soạn Google Docs và Notion (không mất chữ, không nhân đôi).
4. **Hệ thống:** khởi động lại máy xem EnVi tự chạy; nghe Narrator ở cửa sổ Cài đặt; kéo sang màn hình 150%; chụp ảnh sáng và tối.
5. **Cập nhật:** thử bản portable trên tài khoản thường thật (CI mới dùng token hạn chế) và bản x86. Chỉ thử được trọn vòng khi có bản mới hơn 1.0.41.

## Cách kiểm đã dùng được trên Mac (làm tương tự cho Windows)

- Trang thử nội bộ tự gửi nội dung ô về máy chủ `127.0.0.1` để đọc lại, không dựa vào ảnh chụp.
- Đưa con trỏ về trạng thái sạch trước mỗi ca (bấm mũi tên trái trên ô rỗng), nếu không chữ ca trước dính sang ca sau.
- Telex: `ddoij` ra `đọi`, `ddowij` ra `đợi`. Kiểm đáp án trước khi kết luận lỗi.
- Ô mật khẩu chạy cuối cùng, xong đóng trình duyệt thử ngay.
- Dừng gõ khi người dùng chạm chuột hoặc cửa sổ trước mặt đổi.

Báo cáo cuối: đã đạt gì, lỗi nào bắt được (kèm chuỗi gõ và chữ ra), đã sửa PR nào, còn gì chưa kiểm.
