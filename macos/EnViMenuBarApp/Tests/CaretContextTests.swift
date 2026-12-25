// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Đọc chữ trước con trỏ trên một ô nhập thật (cửa sổ của chính bài thử, đặt ngoài màn hình).

import Cocoa

@main
enum Runner {
    /// Cửa sổ thử không được lên trước mặt (tránh cướp phím người dùng) nên phải tự tìm ô nhập.
    static func textArea(_ element: AXUIElement, depth: Int = 0) -> AXUIElement? {
        var role: CFTypeRef?
        AXUIElementCopyAttributeValue(element, kAXRoleAttribute as CFString, &role)
        if role as? String == kAXTextAreaRole as String { return element }
        guard depth < 6 else { return nil }
        for name in [kAXWindowsAttribute, kAXChildrenAttribute] {
            var children: CFTypeRef?
            AXUIElementCopyAttributeValue(element, name as CFString, &children)
            for child in children as? [AXUIElement] ?? [] {
                if let found = textArea(child, depth: depth + 1) { return found }
            }
        }
        return nil
    }

    static func main() {
        let pieces = InjectedText.events("ấn\nđi 😀")
        let hidden = ["com.google.antigravity-ide", "com.microsoft.VSCode", "com.apple.Terminal"]
        guard pieces.count == 7, pieces[0].count == 1, pieces[6].count == 2,
              !hidden.contains(where: CaretContext.isReadable), CaretContext.isReadable("com.apple.Notes") else {
            print("CARET_LOI: chèn nhiều chữ một lượt hoặc đọc ô dòng lệnh"); exit(1)
        }
        guard AXIsProcessTrusted() else { print("CARET_BO_QUA: máy chưa cấp quyền Trợ năng"); return }
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let window = NSWindow(
            contentRect: NSRect(x: -4000, y: -4000, width: 300, height: 100),
            styleMask: [.titled], backing: .buffered, defer: false
        )
        let view = NSTextView(frame: NSRect(x: 0, y: 0, width: 300, height: 100))
        window.contentView?.addSubview(view)
        window.orderBack(nil)
        let long = String(repeating: "chữ ", count: 40)
        let cases: [(String, NSRange, String?)] = [
            ("em đi việt", NSRange(location: 10, length: 0), "em đi việt"),
            ("em đi việt nam", NSRange(location: 5, length: 0), "em đi"),
            ("em đi việt", NSRange(location: 6, length: 4), nil),
            ("em đi", NSRange(location: 0, length: 0), nil),
            // Đọc giữa chừng một từ thì bỏ mẩu đầu.
            ("xx" + long, NSRange(location: 162, length: 0), " " + String(long.suffix(76))),
        ]
        DispatchQueue.global().async {
            var failed = CaretContext.isReadable("com.apple.Terminal")
            Thread.sleep(forTimeInterval: 0.5)
            guard let area = textArea(AXUIElementCreateApplication(getpid())) else {
                // Màn hình đang khóa hoặc chạy trên CI không có phiên GUI: không có cây AX cửa sổ.
                print("CARET_BO_QUA: không thấy cửa sổ AX (màn hình khóa hoặc headless)")
                exit(failed ? 1 : 0)
            }
            for (text, selection, want) in cases {
                DispatchQueue.main.sync {
                    view.string = text
                    view.setSelectedRange(selection)
                }
                let got = CaretContext.textBeforeCaret(in: area)
                if got != want {
                    failed = true
                    print("FAIL \(text.prefix(14)) \(selection): cần \(want ?? "nil"), ra \(got ?? "nil")")
                }
            }
            print(failed ? "CARET_LOI" : "CARET_OK")
            exit(failed ? 1 : 0)
        }
        app.run()
    }
}
