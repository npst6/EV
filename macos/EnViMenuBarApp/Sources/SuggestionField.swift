// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import Cocoa

/// Ô tự điền sẵn phần gợi ý bôi đen: phím Delete đầu tiên chỉ xóa gợi ý, nên thay chữ kiểu thường ra "dđ".
enum SuggestionField {
    case none
    case addressBar
    case launcher
}

enum InjectStep: Equatable {
    case text(String)
    case backspace
}

enum SuggestionPolicy {
    /// Khoảng trắng hẹp không ngắt: gõ vào thì gợi ý biến mất, xóa ngay sau đó thì chữ còn nguyên.
    /// Không dùng dấu cách thường vì trình duyệt hiểu là chọn công cụ tìm kiếm theo từ khóa.
    static let breaker = "\u{202F}"

    static func erase(_ count: Int, clearingSuggestion: Bool) -> [InjectStep] {
        guard count > 0 else { return [] }
        let deletes = [InjectStep](repeating: .backspace, count: clearingSuggestion ? count + 1 : count)
        return clearingSuggestion ? [.text(breaker)] + deletes : deletes
    }

    /// `com.apple.campo` là Spotlight của macOS 27, đo trên máy thật 25/12/2026.
    static func isLauncher(_ bundleId: String) -> Bool {
        ["com.apple.spotlight", "com.apple.campo", "com.raycast.macos", "com.runningwithcrayons.alfred"]
            .contains(bundleId.lowercased())
    }

    /// `roles`: vai trò từ ô đang chọn đi ngược lên cửa sổ. Ô nằm trong trang web thì không tính.
    static func isAddressBar(roles: [String]) -> Bool {
        guard let first = roles.first, ["AXTextField", "AXComboBox", "AXSearchField"].contains(first) else {
            return false
        }
        return !roles.contains("AXWebArea") && (roles.contains("AXWindow") || roles.contains("AXToolbar"))
    }
}

/// Dò ô đang chọn qua Trợ năng. Có thể chậm nên không gọi trên luồng bắt phím.
enum SuggestionProbe {
    static func current(inBrowser: Bool) -> (SuggestionField, AXUIElement?) {
        if let pid = visibleLauncher() {
            return (.launcher, focusedElement(pid))
        }
        guard inBrowser,
              let pid = NSWorkspace.shared.frontmostApplication?.processIdentifier,
              let element = focusedElement(pid) else { return (.none, nil) }
        var roles: [String] = []
        var next: AXUIElement? = element
        // Thanh địa chỉ nằm nông; ô trong trang gặp AXWebArea hoặc hết giới hạn trước khi tới cửa sổ.
        while let node = next, roles.count < 12 {
            guard let role = attribute(node, kAXRoleAttribute) as? String else { break }
            roles.append(role)
            if role == "AXWebArea" || role == "AXWindow" { break }
            next = attribute(node, kAXParentAttribute).flatMap(asElement)
        }
        return SuggestionPolicy.isAddressBar(roles: roles) ? (.addressBar, element) : (.none, nil)
    }

    /// Số ký tự đang bôi đen; `nil` khi app không trả lời.
    static func selectedLength(_ element: AXUIElement) -> Int? {
        guard let value = attribute(element, kAXSelectedTextRangeAttribute),
              CFGetTypeID(value) == AXValueGetTypeID() else { return nil }
        var range = CFRange()
        guard AXValueGetValue(unsafeBitCast(value, to: AXValue.self), .cfRange, &range) else { return nil }
        return range.length
    }

    private static func visibleLauncher() -> pid_t? {
        let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
        let windows = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] ?? []
        for window in windows {
            guard let layer = window[kCGWindowLayer as String] as? Int, layer > 0,
                  let bounds = window[kCGWindowBounds as String] as? [String: Any],
                  let width = bounds["Width"] as? Double, width >= 300,
                  let height = bounds["Height"] as? Double, height >= 36,
                  let pid = window[kCGWindowOwnerPID as String] as? Int32,
                  let id = NSRunningApplication(processIdentifier: pid)?.bundleIdentifier,
                  SuggestionPolicy.isLauncher(id) else { continue }
            return pid
        }
        return nil
    }

    private static func focusedElement(_ pid: pid_t) -> AXUIElement? {
        let app = AXUIElementCreateApplication(pid)
        // Chạy ngoài luồng bắt phím nên chờ được lâu hơn mức chung 50 ms khi máy lag.
        AXUIElementSetMessagingTimeout(app, 0.3)
        return attribute(app, kAXFocusedUIElementAttribute).flatMap(asElement)
    }

    private static func attribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
        var value: CFTypeRef?
        return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
    }

    private static func asElement(_ value: CFTypeRef) -> AXUIElement? {
        CFGetTypeID(value) == AXUIElementGetTypeID() ? unsafeBitCast(value, to: AXUIElement.self) : nil
    }
}
