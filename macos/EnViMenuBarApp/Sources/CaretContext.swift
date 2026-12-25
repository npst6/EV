// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import Cocoa

/// Cắt chữ cần chèn thành từng sự kiện bàn phím.
enum InjectedText {
    static func events(_ text: String) -> [[UniChar]] { text.unicodeScalars.map { Array(String($0).utf16) } }
}

/// Đọc đoạn chữ ngay trước con trỏ để sửa tiếp được từ gõ từ trước (sau khi bấm chuột, mũi tên, đổi cửa sổ).
/// Không ghi ra đâu cả. Có thể chậm nên không gọi trên luồng bắt phím.
enum CaretContext {
    private static let maxLength = 80

    /// Ô của các app này là màn hình dòng lệnh: chỗ con trỏ báo về không phải chỗ đang gõ.
    private static let terminals: Set<String> = [
        "com.apple.terminal", "com.googlecode.iterm2", "com.mitchellh.ghostty", "net.kovidgoyal.kitty",
        "org.alacritty", "dev.warp.warp-stable", "com.github.wez.wezterm",
    ]
    /// IDE có khung dòng lệnh bên trong: ô ẩn ở đó giữ cả chữ đã xóa, đọc vào là sửa nhầm từ.
    private static let editors = [
        "com.microsoft.vscode", "com.vscodium", "com.google.antigravity", "com.todesktop.", "com.exafunction.windsurf",
        "com.jetbrains.", "dev.zed.zed",
    ]

    static func isReadable(_ bundleId: String) -> Bool {
        let id = bundleId.lowercased()
        return !terminals.contains(id) && !editors.contains { id.hasPrefix($0) }
    }

    /// Khoảng cần đọc trước con trỏ; `nil` khi đang bôi đen vì phím xóa sẽ xóa cả đoạn đó.
    static func range(selection: CFRange) -> CFRange? {
        guard selection.length == 0, selection.location > 0 else { return nil }
        let length = min(selection.location, maxLength)
        return CFRange(location: selection.location - length, length: length)
    }

    static func textBeforeCaret(pid: pid_t? = NSWorkspace.shared.frontmostApplication?.processIdentifier) -> String? {
        guard let pid else { return nil }
        let app = AXUIElementCreateApplication(pid)
        AXUIElementSetMessagingTimeout(app, 0.1)
        guard let focused = value(app, kAXFocusedUIElementAttribute),
              CFGetTypeID(focused) == AXUIElementGetTypeID() else { return nil }
        // Timeout AX không tự kế thừa từ `app` xuống phần tử con `focused`: phải đặt rõ 0.1s.
        let focusedElem = unsafeBitCast(focused, to: AXUIElement.self)
        AXUIElementSetMessagingTimeout(focusedElem, 0.1)
        return textBeforeCaret(in: focusedElem)
    }

    static func textBeforeCaret(in element: AXUIElement) -> String? {
        guard value(element, kAXSubroleAttribute) as? String != kAXSecureTextFieldSubrole as String,
              let selected = value(element, kAXSelectedTextRangeAttribute),
              CFGetTypeID(selected) == AXValueGetTypeID() else { return nil }
        var selection = CFRange()
        guard AXValueGetValue(unsafeBitCast(selected, to: AXValue.self), .cfRange, &selection),
              var wanted = range(selection: selection),
              let parameter = AXValueCreate(.cfRange, &wanted) else { return nil }
        var text: CFTypeRef?
        let name = kAXStringForRangeParameterizedAttribute as CFString
        guard AXUIElementCopyParameterizedAttributeValue(element, name, parameter, &text) == .success,
              let result = text as? String, result.utf16.count == wanted.length else { return nil }
        // Đoạn đọc có thể bắt đầu giữa một từ: bỏ mẩu đầu, không thì tưởng mẩu đó là cả từ.
        guard wanted.location > 0 else { return result }
        return result.firstIndex(where: { !$0.isLetter && !$0.isNumber }).map { String(result[$0...]) }
    }

    private static func value(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
        var result: CFTypeRef?
        return AXUIElementCopyAttributeValue(element, name as CFString, &result) == .success ? result : nil
    }
}
