// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import AppKit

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

    mutating func check(system: UInt32, seen: UInt64, secureOwner: pid_t?) -> Verdict {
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
            return .heldBy(owner, warn: deafTicks >= Self.ticksBeforeWarning)
        }
        deafTicks += 1
        if let owner = secureOwner { return .heldBy(owner, warn: deafTicks >= Self.ticksBeforeWarning) }
        return .reconnect(rebuild: deafTicks > 1)
    }

    static func systemKeyCount() -> UInt32 {
        CGEventSource.counterForEventType(.combinedSessionState, eventType: .keyDown)
    }

    static func secureInputOwner() -> pid_t? {
        guard let session = CGSessionCopyCurrentDictionary() as? [String: Any],
              let pid = session["kCGSSessionSecureInputPID"] as? Int, pid > 0 else { return nil }
        return pid_t(pid)
    }

    static func appName(_ pid: pid_t) -> String {
        if let name = NSRunningApplication(processIdentifier: pid)?.localizedName { return name }
        var buffer = [CChar](repeating: 0, count: 1024)
        return proc_name(pid, &buffer, UInt32(buffer.count)) > 0 ? String(cString: buffer) : "?"
    }
}
