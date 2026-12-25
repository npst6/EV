# Luật Phát Triển & Cổng Nghiệm Thu Bắt Buộc — EnVi

Mọi thay đổi mã nguồn, giao diện, bộ cài hoặc phát hành trên **EnVi** bắt buộc tuân thủ các luật dưới đây. Không có ngoại lệ.

## 1. Luật Định Nghĩa Hoàn Thành (Definition of Done — DoD)

Một tính năng chỉ được gọi là **XONG** khi đồng thời thỏa mãn:

1. Có bài kiểm thử thất bại trước khi sửa (**Red-Before-Fix**) và xanh sau khi sửa.
2. Qua trọn bộ **8 cổng tự động** của `./scripts/verify.sh` và **100% mutation kill** của `./scripts/mutate-core.sh`.
3. Chạy được thực tế cho người dùng cuối (có icon, có lối tắt, tự khởi chạy, không thoát ngầm) — nếu chưa chạy tay trên máy thật của OS đích thì **bắt buộc ghi rõ `UNVERIFIED_ON_HOST`**.

## 2. Luật Không Bỏ Sót Đa Nền Tảng (3-OS Parity Gate)

Mỗi khi thay đổi cấu hình, tính năng lõi, icon hoặc bộ cài, bắt buộc kiểm tra đồng bộ cả 3 OS:

- **macOS:** `EnVi.app` + `AppIcon-1024.png` + `PreferencesWindow.swift` + `install-macos.sh` + `EnVi-macos-arm64.dmg`.
- **Windows:** `EnVi.exe` (Tray + `WH_KEYBOARD_LL`) + `EnVi.ico` + native Win32 Settings window (`settings/`) + `install-windows.ps1` + `EnVi-windows-x64.zip`.
- **Linux:** `ev-ime-daemon` + `ev.png` + `ev-settings` + `ev.desktop` + `install-linux.sh` + `EnVi-linux-x86_64.tar.gz` + `.deb`.

## 3. Luật An Toàn Tuyệt Đối Cho Lõi Rust

- Cấm `unwrap()`, `expect()`, `panic!()` trong toàn bộ `crates/*/src/**`.
- Cấm mọi thư viện mạng/telemetry trong `Cargo.toml`.
- Mọi biên `extern "C"` và OS hook callback bắt buộc bọc `std::panic::catch_unwind` + kiểm tra con trỏ `NULL` + chú thích `// SAFETY:`.

## 4. Luật Ngôn Ngữ Tiếng Việt & Từ Điển (Zero False-Corruption)

- Mọi âm tiết trong `VN_VALID_SYLLABLES` (17.678 âm tiết) **không bao giờ** bị `autocorrect_vietnamese_word` làm hỏng.
- Mọi từ điển ngoại lệ Tiếng Anh (`COMMON_EN_EXCEPTIONS`) chỉ tra ở **ranh giới từ (`Space`/dấu câu)** để không cướp tiền tố tiếng Việt (`trên`, `sông`).
- Mọi lỗi tiếng Việt mới phát hiện phải thêm ngay vào `vietnamese_exhaustive_tests.rs` và `docs/guides/LESSONS.md`.

## 5. Luật Remote Desktop & Bảo Mật

- Mặc định `PassThroughToRemote` khi cửa sổ là Remote/VM (chống đụng 2 bộ gõ); `SafeCommit` không bao giờ rò `Backspace` sang máy đích.
- Ô mật khẩu (`IsSecureEventInputEnabled` / `ES_PASSWORD` / `isSecureTextEntry`) luôn luôn `PassThrough`.

## 6. Luật Không Chặn `CGEventTap` / Hook Callback

- Tuyệt đối cấm gọi IPC nặng (`AXUIElementCopyAttributeValue`) hay sleep dài trong hot path của keyboard hook; mọi trạng thái cửa sổ/tab phải cache theo sự kiện (`AXObserver` / `didActivateApplication`).

## 7. Luật Liên Kết Tải & Phát Hành

- Mọi link tải trên `docs/index.html` bắt buộc trỏ thẳng `/releases/latest/download/<tệp>` và được kiểm chứng `HTTP 200`.
- `scripts/install-windows.ps1` bắt buộc bật `TLS 1.2` + `-UseBasicParsing`.

## 8. Luật Bản Quyền & Độc Lập Dự Án

- Mọi tệp mã nguồn mới bắt buộc có header `SPDX-License-Identifier: MIT OR Apache-2.0` + `Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>`.
- Tuyệt đối không nhắc hay sao chép từ dự án/bộ gõ khác.

## 9. Luật Tự Động Hóa & Commit Tiếng Việt

- Mọi commit bắt buộc viết bằng **tiếng Việt rõ ràng** (`feat:`, `fix:`, `docs:`, `style:`, `chore:`).
- Phiên bản `Cargo.toml`, `Info.plist`, `CITATION.cff`, `README.md`, `docs/index.html` đồng bộ tự động qua `scripts/update-readme.py`.

## 10. Luật Trung Thực & Phản Biện Liên Tục

- Không bao giờ báo "xong" nếu chưa chạy lệnh kiểm chứng thực tế.
- Sau mỗi mốc phát hành, cập nhật `docs/guides/OPTIMIZATION_PROPOSALS.md` và chủ động chỉ ra nhược điểm thật sự còn tồn tại.

## 11. Luật Tối Ưu Tài Nguyên Tuyệt Đối (Dung lượng · RAM · CPU · GPU/VGA)

Mọi tính năng hoặc dữ liệu mới **bắt buộc** tự chủ tối ưu đồng thời 4 tài nguyên trước khi kết thúc (không chờ nhắc):

- **Dung lượng (Disk/Binary):** Dữ liệu từ điển lớn phải dùng cấu trúc nén nhị phân không relocation (`Bloom filter` / `include_bytes!`, tuyệt đối không sinh hàng chục nghìn `&str`). Khóa trần tự động tại Cổng 9 `verify.sh`: `en_dict.bin + vn_dict.bin ≤ 300 KB`, `docs/envi_wasm.wasm ≤ 450 KB`, `EnVi.app ≤ 1.0 MB` (`opt-level = "z"`, `lto = true`, `-Osize`, `-dead_strip`, `strip`).
- **RAM:** Giải phóng toàn bộ cửa sổ Cài đặt (`prefsWindow = nil`) khi đóng; dùng `URLSessionConfiguration.ephemeral` (0 cache SQLite); giữ `phys_footprint` macOS chạy nền `≤ 15 MB` và lõi mobile `≤ 256 KiB`.
- **CPU:** Cấm tuyệt đối IPC/đọc-ghi đĩa đồng bộ trên main thread hoặc trong hook phím; chỉ vẽ lại đúng thành phần thay đổi; độ trễ xử lý phím lõi Rust **P99 < 50 µs** (`O(1)` tra từ điển).
- **GPU / VGA:** Không lồng nhiều lớp `NSVisualEffectView` / `CAGradientLayer` / `shadow` thừa; cache trạng thái để không vẽ lại icon định kỳ; hủy mọi timer khi đóng cửa sổ để **0% tải GPU khi chạy nền**.

### 12. Nhật ký lỗi bất biến & Cổng chống tái phạm (Zero-Repeat Bug Registry)

- **MỌI lỗi đã từng xảy ra và được sửa** PHẢI được ghi ngay 1 dòng vào `docs/guides/LESSONS.md` (Ngày · Triệu chứng · Nguyên nhân gốc · Cách sửa & Cổng chặn).
- **Không được chỉ sửa bằng miệng:** Mỗi lỗi nghiêm trọng phải có ít nhất 1 test hồi quy (unit/integration/exhaust) hoặc 1 kiểm tra tự động trong **Gate 10 (`scripts/verify.sh`)** để đảm bảo không bao giờ tái phạm.
- **Mọi AI trước khi sửa code** BẮT BUỘC đọc `docs/guides/LESSONS.md` để không lặp lại bất kỳ sai lầm cũ nào.

### 13. Luật Báo Cáo Nhược Điểm & Vấn Đề Phải Kèm Đề Xuất Xử Lý Có Phản Biện

- **MỌI lần liệt kê nhược điểm, lỗi hoặc vấn đề** trong dự án BẮT BUỘC đi kèm ngay bên dưới từng mục:
  1. **Đề xuất cách xử lý cụ thể** (nên làm hay cố tình không làm / trì hoãn).
  2. **Tư duy phản biện & giải thích lý do** (tại sao chọn hướng đó, rủi ro nếu làm vội hoặc làm sai hướng, đánh đổi về độ ổn định/hiệu năng/chi phí bảo trì).
- Tuyệt đối không chỉ liệt kê vấn đề suông rồi bỏ lửng cho người dùng tự đoán hướng giải quyết.

### 14. Luật viết mã dễ đọc, dễ bảo trì

- Mỗi tệp một việc, dưới 800 dòng. Tệp lớn có từ trước chỉ được nhỏ đi (trần ghi trong `scripts/check-layout.py`).
- Đoạn mã lặp lại thì gộp thành một hàm có tên rõ nghĩa. Ví dụ đổi Việt/Anh trên Windows từng viết ở bốn chỗ, nay là `flip_vietnamese`.
- Phần quyết định viết thành hàm thuần để kiểm được trên mọi máy; phần gọi hệ điều hành để mỏng.
- Mỗi trạng thái chỉ có một nơi giữ. Cửa sổ và menu đọc lại từ nơi đó, không giữ bản riêng.
- Không báo "đã xong" trước khi việc chạy xong; thất bại cũng phải báo cho người dùng.
- Không có phím tắt hay chế độ ẩn mà người dùng không nhìn thấy.

### 15. Cách nghĩ khi sửa lỗi

- Chưa có bằng chứng thì chưa kết luận nguyên nhân; ghi rõ phần nào là suy ra.
- Sửa cả loại lỗi, không chỉ ca vừa gặp: tìm mọi chỗ dùng cùng cách làm trước khi báo xong.
- "Chưa biết", "không có" và "sai" là ba kết quả khác nhau. Hỏi không được thì không được nhớ là "không".
- Trước khi bỏ một giới hạn hay chốt chặn, ghi rõ nó đang chặn gì và thay bằng gì.
- Vá ba lần mà lỗi hiện ra chỗ khác thì dừng, xem lại cách thiết kế.
- Kiểm biên dịch không phải là chạy thử. Chưa gõ thật trên hệ đó thì không phát hành cho hệ đó.
- Bài kiểm phải hỏng trên bản cũ. Chờ đúng điều kiện, không chờ một khoảng cố định rồi đoán.
- Luật không được sai thì phải có máy chặn (ca kiểm, cổng trong `verify.sh`, CI); lời dặn chỉ để giải thích.

### 16. Bảng ở biểu tượng EnVi

- Việc tự làm được thì tự làm, không thêm dòng vào bảng. Muốn tắt thì có công tắc trong Cài đặt.
- Dòng cảnh báo chỉ hiện khi người dùng phải làm gì đó, xong thì tự mất.
