# Lịch sử phiên bản EnVi (Changelog)

> Tài liệu này được sinh tự động bởi `scripts/update-changelog.py` từ Git tags & commits.

## [v1.0.51](https://github.com/npst6/EnVi/releases/tag/v1.0.51) — 2026-12-27

- Sửa lỗi copy 2 chiều điều khiển từ xa và lệch chữ khi xóa đi viết lại trên Win/macOS/Linux (v1.0.51) (`a050642`)
- Sửa copy 2 chiều điều khiển từ xa và lỗi xóa đi viết lại trên Win/macOS/Linux (#67) (`fb2afda`)

## [v1.0.50](https://github.com/npst6/EnVi/releases/tag/v1.0.50) — 2026-12-26

- Tối ưu UI/UX chuẩn Apple 3 HĐH: nút Cập nhật trang Thông tin, tự ghim khay ngoài và siết bảo mật RAM/symlink (v1.0.50) (`b5af7cb`)
- Tối ưu UI/UX chuẩn Apple 3 HĐH: nút Cập nhật trang Thông tin, tự ghim khay ngoài và siết bảo mật RAM/symlink (#66) (`a89a1c5`)

## [v1.0.49](https://github.com/npst6/EnVi/releases/tag/v1.0.49) — 2026-12-26

- Hoàn thiện Quick Tray Popup Windows 11, link tải trực tiếp & ARM64, bảo mật RAM DPAPI và fcitx5 C++20 (v1.0.49) (`56a9c3b`)
- Biên dịch thật fcitx5 C++ + kiểm cú pháp Android JNI trên CI & tách gọn hook.rs/test_linux_unit.py (#65) (`c656831`)
- Thêm link tải trực tiếp EnVi.exe & ARM64 trên web, vệt mờ cuộn Cài đặt và xóa RAM bản rõ DPAPI (#64) (`df4a3c7`)
- Nâng cấp UI/UX Bảng điều khiển nhanh Windows 11, điều hướng phím và siết bảo mật ARM64 updater (#63) (`b067582`)

## [v1.0.48](https://github.com/npst6/EnVi/releases/tag/v1.0.48) — 2026-12-26

- Thay menu chuột phải Windows bằng Bảng điều khiển nhanh Windows 11 và cài đặt 0-click 3 HĐH (v1.0.48) (`affaaa4`)
- Sửa lệch khóa install-windows.ps1 và tự động hóa cài đặt 0-click trên cả 3 HĐH (`2cd9d97`)

## [v1.0.47](https://github.com/npst6/EnVi/releases/tag/v1.0.47) — 2026-12-26

- Sửa CurPageChanged chỉ tự bấm Install khi mở tay (giữ exit 0 cho /VERYSILENT) (v1.0.47) (`397a06d`)

## [v1.0.46](https://github.com/npst6/EnVi/releases/tag/v1.0.46) — 2026-12-26

- Sửa lỗi EnVi-Setup.exe bị che nút Cài đặt và tự bấm Install 1-click (v1.0.46) (`aa6ed30`)
- Sửa lỗi EnVi-Setup.exe bị OuterNotebook che khuất nút Cài đặt và tự bấm Install 1-click (`f3ba9fb`)

## [v1.0.45](https://github.com/npst6/EnVi/releases/tag/v1.0.45) — 2026-12-26

- Sửa lỗi EnVi-Setup.exe không cài đè được khi bản cũ đang chạy nền (v1.0.45) (`20a16b8`)
- Sửa lỗi EnVi-Setup.exe không cài đè được khi bản cũ đang chạy nền (`d305cf5`)

## [v1.0.44](https://github.com/npst6/EnVi/releases/tag/v1.0.44) — 2026-12-26

- Bổ sung ARM64 Windows/Linux, chế độ macOS IMK, Linux fcitx5, Android JNI và khung ký OS (v1.0.44) (`ef83450`)
- Sửa tương thích PowerShell 5.1 khi giải mã DPAPI trong test-windows-typing.ps1 (`53ad297`)
- Bổ sung Android JNI + Manifest, mô-đun C++ fcitx5 và tách gọn tệp nguồn vượt trần 800 dòng (#62) (`e534c54`)
- Bổ sung ARM64, khung ký OS, chế độ macOS IMK, cầu nối Linux fcitx5 và kiểm biên dịch Android (#61) (`c142b25`)

## [v1.0.43](https://github.com/npst6/EnVi/releases/tag/v1.0.43) — 2026-12-26

- Hỗ trợ phát hành 1-click Windows và xoay khóa ký cập nhật Ed25519 (v1.0.43) (`19788c5`)
- chore(release): hỗ trợ phát hành 1-click trên Windows và tự chờ CI ký đủ 3 hệ (`51d525a`)

## [v1.0.42](https://github.com/npst6/EnVi/releases/tag/v1.0.42) — 2026-12-26

- Đóng gói all-in-one, chống lag Windows, im lặng 3 hệ, sửa gợi ý web và Linux IBus (v1.0.42) (`b66581d`)
- fix(win): không chặn đồng bộ Clipboard ngược sang máy điều khiển và thoát sớm Win+* (#59) (`d811d64`)
- feat(linux,ci): đồng bộ Phím chuyển Cài đặt Linux & gộp đo phủ E2E Windows CI (#58) (`3009cdd`)
- perf(win): chống lag khi máy CPU 100%, tăng nét UI Windows, thêm verify.ps1 và báo cáo hằng ngày (#56) (`38cdcf6`)
- build(win): đóng gói EnVi.exe tất cả trong 1 (nhúng biểu tượng PE, bỏ DLL và .ico rời) (#55) (`cfe6f2c`)
- fix(win): dọn gợi ý tự điền đang bôi đen trong trang web (#54) (`573bd46`)
- docs: bàn giao việc Windows cho Antigravity (#53) (`7a3e629`)
- docs: ghi các lỗi gõ trên web còn mở vào bảng việc (#52) (`a412525`)

## [v1.0.41](https://github.com/npst6/EnVi/releases/tag/v1.0.41) — 2026-12-26

- Sửa tự cập nhật bản portable Windows, mất chữ khi sửa dấu, ô gợi ý tự điền trên web và chữ đôi tiếng Anh (v1.0.41) (`42103e2`)
- Sửa tự cập nhật bản portable và mất chữ trên IBus; thêm bài gõ thật trên Linux (#50) (`67caeeb`)
- fix(mac): ô gợi ý tự điền trong trang web không còn ra 'dđã', 'nguười' (#51) (`e8611fd`)
- fix(core): không nuốt chữ đôi trong "pass.", "offline", "offshore", "affront" (#49) (`a3df857`)
- docs: cập nhật bảng việc sau khi kiểm vòng tự cập nhật và Windows trên máy CI (#48) (`273ed52`)

## [v1.0.40](https://github.com/npst6/EnVi/releases/tag/v1.0.40) — 2026-12-26

- Phát hành bản mới để kiểm trọn vòng tự cập nhật; gia cố bài gõ thử Windows (v1.0.40) (`6a656b3`)
- test(win-ci): chờ ô chữ thật sự nhận phím trước khi chấm, giành lại focus chắc hơn (#47) (`07c3d04`)
- test(linux): thêm bộ mock unit test nâng độ phủ Linux Python lên ~80% và sửa MD056 (#46) (`95d77a3`)
- fix(win-ci): chặn pwsh nuốt lỗi Clippy Windows, sửa mod.rs:336 và phủ 100% text.rs (#45) (`8141b56`)
- chore(ci): khóa vĩnh viễn cổng chống tái diễn cảnh báo Markdown trên local và CI (#44) (`14d0ed6`)
- chore(docs): xóa sạch 100% cảnh báo markdownlint trên toàn bộ 19 tệp .md (#43) (`33477dd`)
- Thêm .markdownlint.json và dọn sạch MD031/MD029 trên README.md, CONTRIBUTING.md và toàn bộ .md (`051ec3d`)
- Chuẩn hóa AGENTS.md sang tiếng Anh ngắn gọn để tiết kiệm token, giữ tiếng Việt cho trả lời/comment/commit (`bc45cee`)
- Dọn sạch 100% cảnh báo vàng Markdownlint (MD022/MD032/MD034) trên AGENTS.md và toàn bộ 15 tệp .md (`fd6b1b8`)
- Thêm bộ test Swift EnViConfigTests, đo phủ ibus-engine-ev và bật llvm-cov trên runner Windows CI (`f133b74`)
- Đổi '6'|'7'|'8'|'9' thành '6'..='9' trong rush.rs đạt Clippy Rust 1.101 trên CI (`b1e42ca`)
- Đẩy độ phủ kiểm thử toàn workspace Rust lên 93%+ (core-ime >= 96%, ime-protocol ~98%) (`a9496a0`)

## [v1.0.39](https://github.com/npst6/EnVi/releases/tag/v1.0.39) — 2026-12-26

- Sửa cú pháp đóng ngoặc Inno Setup EnVi.iss cho mục tự khởi động Windows và tăng hạn chờ release.py (`3c2073d`)
- Đồng bộ giao diện 3 HĐH, sửa dấu giữa từ, kiểm chữ ký Ed25519 bộ cài và vá toàn bộ kiểm toán Tầng 4 (v1.0.39) (`2d21aab`)
- Sửa triệt để toàn bộ nhược điểm kiểm toán Tầng 4 trên Bộ lõi, macOS, Windows, Linux, Bộ cài, Web và CI (`1f08870`)
- Thêm sửa dấu giữa từ trên Windows/Linux (bỏ ô mật khẩu) và bộ tự đối chiếu chữ trong RAM (`d9a6099`)
- Hoàn tất toàn bộ mục kiểm toán phản biện 3 HĐH, lõi gõ, Web và kiểm chữ ký Ed25519 bộ cài (`a774cc0`)
- Cập nhật kích thước 776x520 cho script chụp ảnh Cài đặt Windows trên CI (`55b0e23`)
- Đồng bộ và tối ưu giao diện Cài đặt cả 3 HĐH (Mac, Windows, Linux): 776x520 gọn gàng và thẻ trắng chuẩn Apple (`6351c91`)
- Dọn sạch cảnh báo IDE: chú thích import-not-found cho GTK/IBus Linux và xóa CSS trùng/biến sai trong docs/index.html (`ec2c614`)

## [v1.0.38](https://github.com/npst6/EnVi/releases/tag/v1.0.38) — 2026-12-26

- Sửa lỗi sâu đa nền tảng, cách ly luồng bắt phím, mã hóa Linux và chuẩn hóa cấu trúc (v1.0.38) (`74ae82f`)
- Tầng 3 macOS & Linux: map KeypadEnter, đặt AX timeout cho focused, vá RemoteTab/CapsLock/GTK/Homebrew và lưu bài học (`26b2877`)
- Tầng 3 Bộ lõi & Từ điển: loại 10 âm tiết sai chính tả, bảo vệ camelCase/ALL-CAPS, vá macro/ngiax/yến và HeldKey tràn 49,7 ngày (`e99cb1e`)
- Tầng 3 Windows: vá tràn INPUT gây dính Shift, tính lại commit_mode sau ô mật khẩu, chống đua UIA và vá menu khay (`c0dd8e3`)
- Hướng 2B: Tách win32_tray.rs thành 5 tệp dưới 780 dòng, đưa autopilot về 0 findings (`5b6ddc1`)
- Hướng 2A: Tách EnViMenuBarMain.swift thành 4 tệp dưới 650 dòng và xóa trần check-layout (`71985a8`)
- Hướng 3: Khép kín CI (7 bộ Swift test, ev_updater, py_compile), bỏ ép SSE4.2 Linux, mở PR cho auto-corpus và kiểm đủ gói Linux trong sign-release (`2e6218f`)
- Hướng 1: Cách ly luồng bắt phím Windows và macOS (0 IPC trên đường nóng), nâng DPI v2 và tách EnViConfig.swift (`eab1c94`)
- Lưu 11 bài học mới từ đợt kiểm toán phản biện PR #16-#20 vào LESSONS.md (`a02588c`)
- Sửa các lỗi P1 đa nền tảng: auto_to_unicode, auto_capitalize, dọn .tmp đĩa đầy, trap verify/mutate, nút copy STK và cập nhật TASKS (`9cfab26`)
- Sửa các lỗi P0 Windows và Linux: vá UAF HFONT, GlobalSize, GdipDisposeImage, AltGr, SIGUSR1, RELOAD FocusContext và bảo vệ sealed (`a6bd062`)
- Sửa các lỗi P0 macOS và phát hành: vá UAF handle, kiểm CFGetTypeID, đồng bộ quyền Trợ năng, UNIVERSAL=1 và hoàn nguyên install-macos (`4e62f33`)

## [v1.0.37](https://github.com/npst6/EnVi/releases/tag/v1.0.37) — 2026-12-25

- Tự cập nhật ngầm 3 OS, giao diện sắc nét và sửa lỗi bộ lõi (v1.0.37) (`b876a26`)
- fix: sửa lỗi z xóa dấu + tiếng Anh, baroa và từ tiếng Anh có chữ đôi (`96c4857`)
- docs: Việt hóa và bổ sung đầy đủ chú thích Windows, Linux và scripts (Đợt 3 & 4) (`9fa4a7b`)
- docs: Việt hóa và bổ sung đầy đủ chú thích bản macOS (Đợt 2) (`b557d5f`)
- docs: Việt hóa và bổ sung đầy đủ chú thích bộ lõi Rust (Đợt 1) (`f28da0e`)
- fix: dọn sạch cảnh báo vàng Python và liên kết Markdown hỏng (`c1e7ca2`)
- ui: làm sắc nét giao diện Cài đặt đồng bộ Mac, Windows và Linux (`ef51ebb`)
- feat: tự cập nhật ngầm khi đang chạy trên cả Mac, Windows và Linux (`ac80978`)

## [v1.0.36](https://github.com/npst6/EnVi/releases/tag/v1.0.36) — 2026-12-25

- Sửa lỗi giữ phím (v1.0.36) (`a6ab81a`)
- Đồng bộ đủ số phiên bản khi phát hành (`d20df75`)
- fix: cập nhật bản Mac xong luôn mở lại được EnVi (`3ee24f6`)
- fix: khóa bàn phím vừa nhả thì không nối lại bộ bắt phím giữa chừng (`2eda9b6`)
- fix: giữ phím hơi lâu không còn làm hỏng từ; tự cập nhật khi máy rảnh (`649680e`)
- fix: báo ngay khi app khác khóa bàn phím, Cài đặt Mac dùng khung của Apple (`b38807f`)
- Thêm ca kiểm: lưu đoạn vừa gõ không bao giờ giữ chữ trong ô mật khẩu (`bee946a`)
- Dựng lại cửa sổ Cài đặt Windows theo chuẩn giao diện chung (`ad2e734`)
- fix: Linux không còn tự bật cửa sổ Cài đặt mỗi lần đăng nhập (`21dbb8a`)
- feat: dựng lại cửa sổ Cài đặt Linux theo chuẩn giao diện chung (`f6a6f26`)
- feat: Cài đặt Mac dựng lại theo chuẩn giao diện chung (`05344ea`)
- docs: một chuẩn giao diện chung cho Mac, Windows, Linux (`af01cfb`)

## [v1.0.35](https://github.com/npst6/EnVi/releases/tag/v1.0.35) — 2026-12-25

- v1.0.35: tự tắt bộ gõ khác, sửa gõ chập chờn và gõ trong thanh địa chỉ, mã hóa gõ tắt, Cài đặt mới (v1.0.35) (`14ed3b9`)
- fix: sửa lỗi Windows, tự tắt bộ gõ khác trên Windows; thêm bảng việc và cổng giữ dự án gọn (`664d9d8`)
- feat: tự tắt bộ gõ khác, mã hóa gõ tắt, Cài đặt gọn theo kiểu macOS; sửa 10 lỗi Mac (`8199216`)
- chore: quy tắc tự dọn rác cho mọi AI, đổi nốt tên EV trong mã (`8ca514d`)
- refactor: đổi đường dẫn kho và trang web sang npst6/EnVi (`e115669`)
- refactor: đổi mọi tên còn sót thành EnVi (`68acb8f`)
- fix: thanh địa chỉ và Spotlight không còn ra "dđ"; tự khởi động cùng máy (`644f8f5`)
- fix: gõ var ra "vả" khi chat, giữ var khi viết code (`0df7a78`)
- fix: máy tải nặng không còn ra cả câu chữ thô khi macOS ngắt bộ bắt phím (`3bf73e7`)
- feat: gõ nhanh phụ âm, gõ tắt khi ở tiếng Anh; sửa lỗi mũ sai vần, phím tắt lặp, báo kết quả giả (`4846fc8`)
- feat: cửa sổ cài đặt mới, viết hoa đầu câu, nhập / xuất gõ tắt, sẵn bước công chứng (`2309c71`)
- fix: vừa gõ vừa xóa không còn mất dấu / dư chữ; thêm phím tắt lưu đoạn gõ lỗi (`388a01d`)

## [v1.0.34](https://github.com/npst6/EnVi/releases/tag/v1.0.34) — 2026-12-24

- v1.0.34: sửa bản Windows không build được sau khi đổi tên thành EnVi (v1.0.34) (`618bdbb`)
- fix: đổi tên tệp manifest Windows theo tên EnVi (v1.0.33 build lỗi) (`b3d5192`)

## [v1.0.33](https://github.com/npst6/EnVi/releases/tag/v1.0.33) — 2026-12-24

- v1.0.33: đổi tên thành EnVi, sửa gõ chập chờn và xóa nhầm chữ (v1.0.33) (`9c73b10`)
- feat: đổi tên bộ gõ VnKey thành EnVi (trùng tên bộ gõ khác) (`2b094f6`)
- fix: hết xóa nhầm chữ sau hai dấu cách, mất Enter/Tab và giữ bộ đệm cũ khi đổi Việt/Anh (`d309198`)
- fix: gõ tiếng Việt không còn tự nhảy sang tiếng Anh khi đổi app (Mac + Windows) (`a4abee6`)

## [v1.0.32](https://github.com/npst6/EnVi/releases/tag/v1.0.32) — 2026-12-24

- v1.0.32: cross-window focus-epoch & HWND guards, Shift re-press safety, and remote URL probe pre-filter (v1.0.32) (`72b474c`)
- v1.0.31: familiar Ctrl+Shift & F5/F6/F9 defaults, Rust FFI/memory soundness, zero-PowerShell WinHTTP + macOS IPC/RAM optimization, and website upgrades (v1.0.31) (`9f095dc`)
- fix: deep OS input stack, security, concurrency & core-ime fixes (pass/buffer/error, dDi/aA, VNI undo, Win32 15ms hook timeout, Shift preserve, Clipboard History exclude, macOS data-race & updater lock) (v1.0.30) (`f41fd65`)
- ui: add GDI+ vector icons, hover states & tactile depth on Win32 Settings + Sequoia material & breathing room on macOS Settings (v1.0.29) (`25519cb`)
- fix: eliminate web-typing English fallback (strict URL remote check, no title reset, VN-first Smart Restore, streak repeat guard & default autocomplete fix) (v1.0.28) (`bc5cfad`)
- feat: redesign Win32 Settings 1:1 with macOS, always-on quiet auto-update, remove keylog code & shorten Update label (v1.0.27) (`1cdca56`)
- ui: simplify Windows tray right-click menu to match clean macOS layout (v1.0.26) (`97b2ad7`)
- feat: quiet menu-only updates (Win+Mac), crisp Segoe UI Win32 Settings, compact installer & Apple-style website spacing (v1.0.25) (`7144334`)
- perf: zero-alloc SendInput stack buffer, cached HKL, <5us remote bypass & broader remote app/web coverage (v1.0.24) (`419b84d`)
- fix: load UIAutomationTypes + Document URL probe on Windows PS 5.1 & normalize macOS Fullscreen remote hosts for true dual-V (v1.0.23) (`9cc1c39`)
- fix: true dual-V auto-yield (Win UIAutomation URL probe + Mac Fullscreen title strip), aligned Apple icon grid, release launch race (v1.0.22) (`1fdec69`)
- style(win): Apple HIG airy spacing (48px rows, above-card headers, inset hairline dividers) (v1.0.21) (`7b84d13`)
