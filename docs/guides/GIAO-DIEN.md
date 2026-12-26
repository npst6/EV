# Chuẩn giao diện EnVi (Mac, Windows, Linux)

Bản Mac dùng thẳng khung của Apple (SwiftUI `Form`, `NavigationSplitView`), không tự vẽ; số đo dưới đây dành cho Windows và Linux dựng theo cho giống.

Một thiết kế, ba bản dựng. Đổi ở đây trước rồi mới đổi mã, và đổi cả ba nơi trong cùng đợt.
Chữ Việt / Anh lấy nguyên từ `macos/EnViMenuBarApp/Sources/SettingsPages.swift`; chỉ khác tên phím
(`Control + Option` thành `Ctrl + Alt`), "thanh menu" thành "khay hệ thống", "máy Mac" thành "máy tính".

## Màu (sáng / tối)

| Tên | Sáng | Tối |
|---|---|---|
| nền cửa sổ | F5F5F7 | 1E1E1E |
| tấm cột trái | EFEFF2 | 2A2A2C |
| thẻ | FFFFFF | 282828 |
| đường kẻ | đen 10% | trắng 12% |
| chữ chính | 000000 90% | FFFFFF 92% |
| chữ phụ | 000000 66% | FFFFFF 70% |
| rê chuột lên hàng | đen 3% | trắng 4,5% |
| nút phụ | đen 6% | trắng 10% |
| công tắc tắt | đen 12% | trắng 18% |
| nhấn (công tắc bật, mục đang chọn, nút chính) | 0088FF | 0091FF |

Ô biểu tượng: Gõ phím xanh dương 0088FF / 0091FF · Gõ tắt chàm 6155F5 / 6D7CFF · Ứng dụng lục 34C759 / 30D158 ·
Hệ thống xám 8E8E93 / 98989D · Thông tin lam 00C3D0 / 00D2E0. Màu chuyển nhẹ: trên pha 22% trắng, dưới nguyên màu.

## Kích thước (điểm, nhân theo tỉ lệ màn hình)

- Cửa sổ gọn **584 × 468**, không đổi cỡ khi chuyển trang (kết hợp tinh hoa gọn gàng 1 tầm mắt + vật liệu nổi khối Apple HIG / Windows 11 Fluent).
- Thanh đầu cố định cao 86: hàng 1 hiển thị logo 26 + `EnVi vX.Y.Z` bên trái và chấm xanh trạng thái bên phải; hàng 2 là **thanh 5 Tab ngang dạng viên thuốc** (`Gõ · Gõ tắt · Ứng dụng · Hệ thống · Thông tin`, cao 30, bo 6), tab đang chọn nổi khối xanh dương có bóng mềm.
- Nội dung: lề trái 16, lề phải 16, bề rộng thẻ **như nhau ở mọi trang** (`552px`) dù có thanh cuộn hay không.
- Tên nhóm 13 nửa đậm, cách thẻ 5; nhóm cách nhóm 10.
- Thẻ bo 12, nền trắng tinh ở Sáng (`#FFFFFF`) nổi trên nền `#F5F5F7` có **bóng đổ mềm 2 tầng** + viền mảnh 1px. Hàng cao 44 (có dòng phụ) hoặc 36; lề trong 14; kẻ thụt 14 hai bên.
- Cột trái và nút phụ có viền mảnh cùng tông; ô biểu tượng có viền sáng mảnh bên trong để không chìm vào thanh chọn xanh.
- Thanh chọn phân đoạn (Telex/VNI/VIQR, Sáng/Tối): rãnh bo 8 lót 2, mục đang chọn nổi khối trắng (sáng) hoặc xám sáng `#48484A` (tối) với chữ nửa đậm.
- Chữ hàng 13 thường; dòng phụ 11. Công tắc 38 × 22. Nút cao 24, bo 7. Ô nhập cao 26, bo 7.

## Trang

1. **Gõ phím**: thẻ đầu trang (ô biểu tượng 40, "Gõ tiếng Việt", một câu mô tả, công tắc lớn), rồi Cơ bản, Đặt dấu và
   chính tả, Nâng cao.
2. **Gõ tắt**: hai công tắc; danh sách từ gõ tắt, mỗi mục một hàng (từ tắt nửa đậm, nội dung chữ phụ); hàng nhập mới
   ngay dưới danh sách; Nhập…, Xuất…, Xóa ở góc phải tên nhóm.
3. **Ứng dụng**: một câu giải thích; danh sách app có **biểu tượng thật** và tên, nút xóa ở cuối hàng khi rê chuột hoặc
   chọn; hàng cuối là chọn app đang mở và nút Thêm.
4. **Hệ thống**: giao diện, ngôn ngữ, khởi động cùng máy, quyền, cập nhật, chuyển bảng mã.
5. **Thông tin**: biểu tượng app 96 ở giữa, tên, phiên bản, một câu về riêng tư; thẻ cập nhật phần mềm và báo lỗi gõ bên dưới.

Danh sách trống thì thẻ co lại, hiện một câu hướng dẫn; không để khung trống lớn.

## Cách hoạt động

- Đổi gì có hiệu lực ngay, không có nút Lưu.
- Công tắc trượt 0,18 giây, đổi trang mờ dần 0,12 giây; hệ thống bật "giảm chuyển động" thì bỏ hết.
- Dùng được hoàn toàn bằng bàn phím: Tab, phím cách, mũi tên, ⌘ / Ctrl + 1…5 đổi trang, Esc đóng. Có vòng chọn thấy rõ.
- Trình đọc màn hình đọc được tên và trạng thái từng mục. Tương phản cao thì thẻ có viền.
- Theo chế độ Sáng / Tối của hệ thống và đổi ngay khi hệ thống đổi.

## Nghiệm thu

Chụp đủ 5 trang × Việt / Anh × Sáng / Tối trên từng hệ điều hành và **xem tận mắt từng ảnh**. Không cắt chữ, không
lẫn ngôn ngữ, mép thẻ thẳng hàng giữa các trang.
