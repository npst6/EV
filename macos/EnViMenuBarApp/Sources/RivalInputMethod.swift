// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import Cocoa
import CryptoKit

/// Bộ gõ khác chạy cùng lúc bắt phím trước EnVi rồi sửa chữ, thành lặp chữ và sai dấu (25/12/2026).
/// Đổi tầng bắt phím không chắc thắng vì ai chen sau vẫn đứng trước, nên phải nhận ra và tắt.
enum RivalInputMethod {
    /// Tắt mãi mà bộ gõ kia tự bật lại thì nghỉ một lúc, chỉ còn cảnh báo ở menu.
    static let maxQuits = 3
    static let quitWindow: TimeInterval = 600

    /// SHA-256 của mã app viết thường: kho này không ghi tên sản phẩm khác.
    private static let knownIds: Set<String> = [
        "f2eaddcb8be688891f5563a9acc08be5c2f9ff1f0363382cf74ad94b11e68556",
        "a0e3fb5992fee7fe453f97cc896976c54c8325a1bd9220574b372c8dd373b573",
        "b2d1f6e042519118b108068c8832f85cc02fb72d5018b6fafec16f9cb295a93e",
        "95145d14d029394af0a05a34c6bb1a2fb2ac8b890c8e03b5f4e037363e19b51a",
        "9b1311e0812448544a58413f07d139fb64e9c628ff63c3e90c9e005317d92d86",
        "7ebc82f5b55381032249883680798f4fa6e08de29e85da6bca294d18d19522c0",
        "1605a6b5ef295707649ebfb2d7abc7263e8f21fb1bfb103eab6bba601f6b744c",
        "c0c71cd4b33b58a621b70319792b47e546e3c0473aa5000b81da9b8199abc036",
        "7707e6b24cd3d81f3e21147ceb5612d41c583bd4f0ce4513391b1495270fe47e",
        "72a991ce21fa268a64b7c09b493a38d24f93b950434f6969055b52326a1df311",
        "93fb43e648a02378bd00f3a65379f7ad03f55c939ca40765e07c891b4bbb9f96",
        "fc1c1f783946959593f065497d9a73ad029a09575faa17d174132c559121ae9f",
    ]
    /// "bo go" phải đứng đầu từ, nếu không "Turbo Go…" cũng bị nhận nhầm.
    private static let nameHints = ["viet", "telex", " bo go", " bogo"]

    /// Ứng dụng phím tắt, chia cửa sổ, chỉnh âm lượng cũng chặn phím: chỉ chặn phím thôi thì chưa phải bộ gõ.
    static func isRival(bundleId: String, name: String, blocksKeys: Bool, ownId: String) -> Bool {
        let id = bundleId.lowercased()
        guard blocksKeys, !id.isEmpty, id != ownId.lowercased(), !id.hasPrefix("com.apple.") else { return false }
        if knownIds.contains(digest(id)) { return true }
        let text = (" " + id + " " + name)
            .lowercased()
            .replacingOccurrences(of: "đ", with: "d")
            .folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "en_US_POSIX"))
        return nameHints.contains { text.contains($0) }
    }

    static func digest(_ id: String) -> String {
        SHA256.hash(data: Data(id.utf8)).map { String(format: "%02x", $0) }.joined()
    }

    static func mayQuit(previous: [Date], now: Date) -> Bool {
        previous.filter { now.timeIntervalSince($0) < quitWindow }.count < maxQuits
    }

    /// Bộ gõ đang thật sự chặn phím lúc này; bộ gõ mở mà chưa được cấp quyền thì không tính.
    static func running(ownId: String) -> [NSRunningApplication] {
        var count: UInt32 = 0
        guard CGGetEventTapList(0, nil, &count) == .success, count > 0 else { return [] }
        var taps = [CGEventTapInformation](repeating: CGEventTapInformation(), count: Int(count))
        guard CGGetEventTapList(count, &taps, &count) == .success else { return [] }
        let keyDown = CGEventMask(1) << CGEventType.keyDown.rawValue
        let blocking = taps.prefix(Int(count)).filter {
            $0.enabled && $0.options != .listenOnly && $0.eventsOfInterest & keyDown != 0
        }
        return Set(blocking.map(\.tappingProcess)).sorted()
            .compactMap { NSRunningApplication(processIdentifier: $0) }
            .filter { isRival(bundleId: $0.bundleIdentifier ?? "", name: $0.localizedName ?? "", blocksKeys: true, ownId: ownId) }
    }
}
