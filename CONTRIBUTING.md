# Đóng góp cho EnVi (Contributing Guide)

Cảm ơn bạn đã quan tâm đến **EnVi** — bộ gõ Tiếng Việt mã nguồn mở viết bằng Rust cho macOS, Windows và Linux!

## Yêu cầu môi trường

- **Rust** `1.75+` (`cargo test --workspace`)
- **macOS:** Xcode Command Line Tools (`swiftc`, `iconutil`)
- **Windows:** MSVC Build Tools + Inno Setup (`iscc`) để đóng gói `EnVi-Setup.exe`
- **Linux:** `ibus`, `python3-gi`, `gir1.2-ibus-1.0`

## Quy tắc cốt lõi trước khi gửi Pull Request

1. **100% Offline:** không thêm bất kỳ crate mạng nào vào `crates/*/Cargo.toml`.
2. **An toàn tuyệt đối trong lõi Rust:** không dùng `.unwrap()`, `.expect()`, `panic!()` trong `crates/*/src/**`.
3. **Chạy đủ 10 cổng kiểm thử tự động trước khi commit:**

   ```bash
   python3 scripts/autopilot.py --fix
   ./scripts/mutate-core.sh
   ```

4. **Dữ liệu kiểm thử sạch:** chỉ dùng chuỗi giả lập, tuyệt đối không đưa thông tin cá nhân hoặc dữ liệu thật vào test/log.
5. **Việc cần làm và chỗ để tệp:** xem `docs/guides/TASKS.md` và `docs/guides/PROJECT_MAP.md`.

## Báo lỗi

Mở một Issue mới bằng biểu mẫu [Bug Report](.github/ISSUE_TEMPLATE/bug_report.yml) và ghi rõ hệ điều hành, ứng dụng đang gõ, chuỗi phím bạn gõ và kết quả hiện trên màn hình.

## Giấy phép

Mã bạn gửi vào dự án được phát hành theo **MIT OR Apache-2.0**, không kèm điều kiện nào khác, trừ khi bạn nói rõ trước.
