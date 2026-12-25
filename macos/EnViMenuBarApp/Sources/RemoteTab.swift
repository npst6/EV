// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Nhận ra tab trình duyệt đang điều khiển máy khác, để bộ gõ ở máy kia lo việc gõ dấu.

import Cocoa

/// Một ô trong cây trợ năng. Tách ra để kiểm được bằng cây giả.
protocol PageNode {
    /// `nil` khi app không trả lời kịp, khác với "không có".
    func text(_ attribute: String) -> String??
    func children() -> [Self]?
    func parent() -> Self?
}

enum RemoteTab {
    enum Kind: Equatable {
        case remote
        case local
        /// Trang đang tải hoặc trình duyệt bận: chưa biết. Không được coi là "không phải từ xa".
        case unknown
    }

    private static let exactHosts: Set<String> = [
        "remotedesktop.google.com",
        "windows365.microsoft.com",
        "client.wvd.microsoft.com",
        "rdweb.wvd.microsoft.com",
        "web.rustdesk.com",
        "my.anydesk.com",
        "web.teamviewer.com",
        "web.parsec.app",
        "app.parsec.app",
    ]
    private static let hostSuffixes = [".kasmweb.com", ".meshcentral.com", ".splashtop.com"]
    private static let titleMarkers = [
        "chrome remote desktop", "remotedesktop.google.com", "máy tính từ xa của chrome",
    ]
    private static let maxNodes = 160

    /// Chỉ so tên máy chủ hợp lệ (`http`/`https`), bỏ dấu chấm cuối FQDN để chống vượt mặt.
    static func isRemote(url raw: String) -> Bool {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, trimmed.rangeOfCharacter(from: .whitespacesAndNewlines) == nil else {
            return false
        }
        let lower = trimmed.lowercased()
        let hasLeadingScheme = lower.hasPrefix("http://") || lower.hasPrefix("https://")
        if !hasLeadingScheme, let idx = lower.range(of: "://"),
           !lower[..<idx.lowerBound].contains("/"), !lower[..<idx.lowerBound].contains("?") {
            // Chặn các lược đồ không phải web (vd `javascript://...`).
            return false
        }
        let withScheme = hasLeadingScheme ? trimmed : "https://\(trimmed)"
        guard let rawHost = URL(string: withScheme)?.host?.lowercased() else {
            return false
        }
        let host = rawHost.trimmingCharacters(in: CharacterSet(charactersIn: "."))
        guard host.contains(".") else { return false }
        return exactHosts.contains(host) || hostSuffixes.contains { host.hasSuffix($0) }
    }

    static func isRemote(title: String) -> Bool {
        let lower = title.lowercased()
        return titleMarkers.contains { lower.contains($0) }
    }

    static func kind<Node: PageNode>(window: Node, focused: Node?) -> Kind {
        if let document = window.text("AXDocument") ?? nil, isRemote(url: document) { return .remote }
        var node = focused
        for _ in 0..<12 {
            guard let current = node else { break }
            if let url = current.text("AXURL") ?? nil, isRemote(url: url) { return .remote }
            node = current.parent()
        }
        var queue = [window]
        var head = 0
        var sawPage = false
        var complete = true
        while head < queue.count, head < maxNodes {
            let current = queue[head]
            head += 1
            guard let role = current.text("AXRole") else {
                complete = false
                continue
            }
            if role == "AXWebArea" {
                guard let url = current.text("AXURL") else {
                    complete = false
                    continue
                }
                if let url, isRemote(url: url) { return .remote }
                if let url, url.hasPrefix("http") { sawPage = true }
            } else if role == "AXTextField" || role == "AXComboBox" {
                if let value = current.text("AXValue") ?? nil, isRemote(url: value) { return .remote }
            }
            if let children = current.children() {
                queue.append(contentsOf: children)
            } else {
                complete = false
            }
        }
        return sawPage && complete ? .local : .unknown
    }
}

struct AccessibilityNode: PageNode {
    let element: AXUIElement

    private func read(_ attribute: String) -> (AXError, CFTypeRef?) {
        var value: CFTypeRef?
        let error = AXUIElementCopyAttributeValue(element, attribute as CFString, &value)
        return (error, value)
    }

    func text(_ attribute: String) -> String?? {
        let (error, value) = read(attribute)
        if error == .cannotComplete { return nil }
        return .some((value as? String) ?? (value as? URL)?.absoluteString)
    }

    func children() -> [AccessibilityNode]? {
        let (error, value) = read(kAXChildrenAttribute)
        if error == .cannotComplete { return nil }
        return ((value as? [AXUIElement]) ?? []).map(AccessibilityNode.init)
    }

    func parent() -> AccessibilityNode? { element(kAXParentAttribute) }

    func element(_ attribute: String) -> AccessibilityNode? {
        guard let value = read(attribute).1, CFGetTypeID(value) == AXUIElementGetTypeID() else { return nil }
        return AccessibilityNode(element: value as! AXUIElement)
    }
}
