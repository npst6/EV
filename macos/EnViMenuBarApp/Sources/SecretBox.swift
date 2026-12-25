// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import CryptoKit
import Foundation
import Security

/// Gõ tắt và danh sách ứng dụng có thể chứa địa chỉ, số tài khoản, thói quen dùng máy: mã hóa AES-GCM
/// trên đĩa. Chìa khóa nằm ở tệp riêng chỉ chủ máy đọc được, nên chép mỗi tệp cài đặt đi thì không đọc được.
///
/// Trước đây chìa khóa ở Keychain. App chưa ký bằng tài khoản Apple Developer nên Keychain coi mỗi bản
/// dựng là app lạ và hỏi lại sau mọi lần cập nhật (chủ dự án chốt chuyển ra tệp ngày 25/12/2026).
enum SecretBox {
    /// Bộ đệm khóa có thể thử lại: nếu Keychain đang bị khóa lúc mới đăng nhập thì KHÔNG giữ `nil`
    /// vĩnh viễn, mà thử nạp lại ở lần đọc/ghi kế tiếp để tránh hạ cấp lưu bản rõ.
    final class KeyCache {
        private let lock = NSLock()
        private var cached: SymmetricKey?

        func getOrLoad(_ loader: () -> SymmetricKey?) -> SymmetricKey? {
            lock.lock()
            defer { lock.unlock() }
            if let key = cached { return key }
            if let loaded = loader() {
                cached = loaded
                return loaded
            }
            return nil
        }
    }

    private static let keyCache = KeyCache()

    /// `nil` tạm thời khi chưa lấy được chìa khóa cũ (ví dụ Keychain đang khóa); tự thử lại lần sau.
    static var key: SymmetricKey? {
        keyCache.getOrLoad { loadOrCreateKey(at: defaultKeyFile, oldKey: keychainKey) }
    }

    /// Chìa khóa cũ trong Keychain. "Không có" khác hẳn "bị từ chối": bị từ chối mà tạo chìa mới là mất
    /// đường đọc dữ liệu cũ.
    enum OldKey { case found(Data), none, refused }

    private static var defaultKeyFile: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Application Support")
        return base.appendingPathComponent("EV/settings.key")
    }

    static func seal(_ data: Data, with key: SymmetricKey) -> String? {
        (try? AES.GCM.seal(data, using: key))?.combined?.base64EncodedString()
    }

    static func open(_ text: String, with key: SymmetricKey) -> Data? {
        guard let data = Data(base64Encoded: text), let box = try? AES.GCM.SealedBox(combined: data) else { return nil }
        return try? AES.GCM.open(box, using: key)
    }

    static func loadOrCreateKey(at file: URL, oldKey: () -> OldKey) -> SymmetricKey? {
        if let data = try? Data(contentsOf: file), data.count == 32 { return SymmetricKey(data: data) }
        switch oldKey() {
        case .refused:
            return nil
        case .found(let data):
            // Không ghi được tệp thì lần sau hỏi lại Keychain, dữ liệu vẫn đọc được.
            _ = store(data, at: file)
            return SymmetricKey(data: data)
        case .none:
            let key = SymmetricKey(size: .bits256)
            return store(key.withUnsafeBytes { Data($0) }, at: file) ? key : nil
        }
    }

    /// Tạo tệp với quyền 0600 ngay từ đầu rồi mới đổi tên, để không lúc nào chìa khóa nằm ở tệp mở.
    private static func store(_ data: Data, at file: URL) -> Bool {
        let manager = FileManager.default
        try? manager.createDirectory(
            at: file.deletingLastPathComponent(), withIntermediateDirectories: true,
            attributes: [.posixPermissions: 0o700]
        )
        let draft = file.appendingPathExtension("moi")
        try? manager.removeItem(at: draft)
        guard manager.createFile(atPath: draft.path, contents: data, attributes: [.posixPermissions: 0o600]),
              rename(draft.path, file.path) == 0 else { return false }
        return true
    }

    private static func keychainKey() -> OldKey {
        var found: CFTypeRef?
        let query: [CFString: Any] = [
            kSecClass: kSecClassGenericPassword,
            kSecAttrService: "io.github.npst6.EV.settings-key",
            kSecAttrAccount: "v1",
            kSecReturnData: true,
        ]
        switch SecItemCopyMatching(query as CFDictionary, &found) {
        case errSecSuccess:
            guard let data = found as? Data, data.count == 32 else { return .refused }
            return .found(data)
        case errSecItemNotFound:
            return .none
        default:
            return .refused
        }
    }
}

/// Phần riêng tư của cài đặt.
struct PrivateSettings: Codable, Equatable {
    var macros: [String: String] = [:]
    var bypassApps: [String] = []
    var appInputStates: [String: Bool] = [:]

    var isEmpty: Bool { self == PrivateSettings() }

    init() {}

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        macros = try c.decodeIfPresent([String: String].self, forKey: .macros) ?? [:]
        bypassApps = try c.decodeIfPresent([String].self, forKey: .bypassApps) ?? []
        appInputStates = try c.decodeIfPresent([String: Bool].self, forKey: .appInputStates) ?? [:]
    }

    /// Giữ những gì đang có, chỉ bù phần thiếu.
    mutating func fill(from other: PrivateSettings) {
        macros.merge(other.macros) { current, _ in current }
        appInputStates.merge(other.appInputStates) { current, _ in current }
        bypassApps += other.bypassApps.filter { !bypassApps.contains($0) }
    }
}

/// Cách phần riêng tư nằm trong tệp cài đặt.
struct StoredPrivateSettings {
    private enum Key: String, CodingKey { case sealed, locked }

    var settings = PrivateSettings()
    /// Bản mã hóa chưa mở được (giữ cả 2 trường nếu cùng tồn tại lúc chưa có chìa khóa để không bao giờ mất).
    var locked: String?
    private var preservedSealed: String?

    init() {}

    init(from decoder: Decoder, key: @autoclosure () -> SymmetricKey?) throws {
        let c = try decoder.container(keyedBy: Key.self)
        let sealedBlob = try c.decodeIfPresent(String.self, forKey: .sealed)
        let lockedBlob = try c.decodeIfPresent(String.self, forKey: .locked)
        // Tệp của bản cũ để chữ thường.
        settings = try PrivateSettings(from: decoder)
        guard sealedBlob != nil || lockedBlob != nil else { return }
        let key = key()
        var unopened: [String] = []
        for blob in [sealedBlob, lockedBlob].compactMap({ $0 }) {
            if let key = key, let data = SecretBox.open(blob, with: key),
               let opened = try? JSONDecoder().decode(PrivateSettings.self, from: data) {
                settings.fill(from: opened)
            } else {
                unopened.append(blob)
            }
        }
        if let first = unopened.first {
            locked = first
        }
        if unopened.count > 1 {
            preservedSealed = unopened[1]
        }
    }

    func encode(to encoder: Encoder, key: @autoclosure () -> SymmetricKey?) throws {
        var c = encoder.container(keyedBy: Key.self)
        try c.encodeIfPresent(locked, forKey: .locked)
        if settings.isEmpty {
            try c.encodeIfPresent(preservedSealed, forKey: .sealed)
            return
        }
        if let key = key(), let blob = SecretBox.seal(try JSONEncoder().encode(settings), with: key) {
            try c.encode(blob, forKey: .sealed)
        } else {
            // Không có khóa thì giữ lại khối mã hóa chưa mở được nếu có, và ghi phần mới bằng chữ thường.
            try c.encodeIfPresent(preservedSealed, forKey: .sealed)
            try settings.encode(to: encoder)
        }
    }

    /// Tệp còn phần riêng tư chưa mã hóa hay không.
    static func isPlain(_ data: Data) -> Bool {
        guard let plain = try? JSONDecoder().decode(PrivateSettings.self, from: data) else { return false }
        return !plain.isEmpty
    }
}
