// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import AppKit
import Carbon
import SwiftUI

/// So số phím hệ thống đếm được với số phím EnVi nhận được. 25/12/2026 người dùng gõ ra chữ thô nửa phút
/// trong khi bộ bắt phím báo vẫn bật và nhật ký trống: không có phép so này thì không ai biết phím đi đâu.
struct KeyDeliveryWatch {
    enum Verdict: Equatable {
        case fine
        /// Phím không tới dù không ai chặn: bật lại, vẫn không tới thì dựng lại bộ bắt phím.
        case reconnect(rebuild: Bool)
        /// App khác bật chế độ nhập bảo mật; macOS không đưa phím cho ai khác. `warn` khi đã kéo dài.
        case heldBy(pid_t, warn: Bool)
    }

    /// Dưới mức này có thể chỉ là phím do app khác tự bơm.
    private static let enoughKeys = 3
    private static let ticksBeforeWarning = 3

    private var lastSystem: UInt32?
    private var lastSeen: UInt64 = 0
    private var deafTicks = 0
    /// App ở trước mặt lúc khóa bật, tức app nhiều khả năng đã bật nó.
    private(set) var lockStarter: pid_t?

    enum LockChange: Equatable { case none, began, ended }

    /// macOS luôn báo app đang ở trước mặt là chủ khóa, kể cả khi tiến trình khác giữ (thử 25/12/2026),
    /// nên phải tự nhớ ai ở trước mặt lúc khóa bật.
    mutating func noteLock(isOn: Bool, front: pid_t?) -> LockChange {
        guard isOn else {
            defer { lockStarter = nil }
            return lockStarter == nil ? .none : .ended
        }
        guard lockStarter == nil else { return .none }
        lockStarter = front ?? 0
        return .began
    }

    mutating func check(system: UInt32, seen: UInt64, secureOwner: pid_t?, isLeaked: Bool = false) -> Verdict {
        defer { (lastSystem, lastSeen) = (system, seen) }
        guard let before = lastSystem else { return .fine }
        let typed = system &- before
        if seen != lastSeen {
            deafTicks = 0
            return .fine
        }
        guard typed >= Self.enoughKeys else {
            // Ngừng gõ thì chưa kết luận được gì, giữ nguyên lời báo đang có.
            guard deafTicks > 0, let owner = secureOwner else { return .fine }
            return .heldBy(owner, warn: isLeaked || deafTicks >= Self.ticksBeforeWarning)
        }
        deafTicks += 1
        if let owner = secureOwner { return .heldBy(owner, warn: isLeaked || deafTicks >= Self.ticksBeforeWarning) }
        return .reconnect(rebuild: deafTicks > 1)
    }

    static func systemKeyCount() -> UInt32 {
        CGEventSource.counterForEventType(.combinedSessionState, eventType: .keyDown)
    }

    /// Đang đứng ở ô mật khẩu thật thì khóa là đúng, không báo.
    static func isPasswordFocused(in pid: pid_t) -> Bool {
        let app = AXUIElementCreateApplication(pid)
        AXUIElementSetMessagingTimeout(app, 0.2)
        var focused: CFTypeRef?
        guard AXUIElementCopyAttributeValue(app, kAXFocusedUIElementAttribute as CFString, &focused) == .success,
              let focused, CFGetTypeID(focused) == AXUIElementGetTypeID() else { return false }
        var subrole: CFTypeRef?
        // SAFETY: kiểu đã kiểm ngay trên.
        AXUIElementCopyAttributeValue(unsafeBitCast(focused, to: AXUIElement.self), kAXSubroleAttribute as CFString, &subrole)
        return subrole as? String == kAXSecureTextFieldSubrole as String
    }

    static func appName(_ pid: pid_t) -> String {
        if let name = NSRunningApplication(processIdentifier: pid)?.localizedName { return name }
        var buffer = [CChar](repeating: 0, count: 1024)
        return proc_name(pid, &buffer, UInt32(buffer.count)) > 0 ? String(cString: buffer) : "?"
    }
}

/// Bảng nhỏ dưới thanh menu, không cướp con trỏ. Người gõ nhìn vào chữ chứ không nhìn biểu tượng, nên chỉ đổi
/// biểu tượng thì họ tưởng bộ gõ hỏng.
final class KeyHeldPanel {
    private var panel: NSPanel?

    func show(title: String, note: String, action: @escaping () -> Void) {
        hide()
        let host = NSHostingView(rootView: KeyHeldView(title: title, note: note) { [weak self] in
            self?.hide()
            action()
        })
        let size = host.fittingSize
        let panel = NSPanel(contentRect: NSRect(origin: .zero, size: size), styleMask: [.borderless, .nonactivatingPanel],
                            backing: .buffered, defer: false)
        panel.contentView = host
        panel.level = .statusBar
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        if let area = NSScreen.main?.visibleFrame {
            panel.setFrameOrigin(NSPoint(x: area.midX - size.width / 2, y: area.maxY - size.height - 12))
        }
        panel.orderFrontRegardless()
        self.panel = panel
        DispatchQueue.main.asyncAfter(deadline: .now() + 10) { [weak self, weak panel] in
            if let panel, self?.panel === panel { self?.hide() }
        }
    }

    func hide() {
        panel?.orderOut(nil)
        panel = nil
    }
}

private struct KeyHeldView: View {
    let title: String
    let note: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Image(systemName: "lock.fill").font(.title2).foregroundStyle(.orange)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(.headline)
                    Text(note).font(.subheadline).foregroundStyle(.secondary)
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        }
        .buttonStyle(.plain)
        .fixedSize()
    }
}
