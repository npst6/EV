// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import CryptoKit
import Foundation
import Security

/// Gõ tắt và danh sách ứng dụng có thể chứa địa chỉ, số tài khoản, thói quen dùng máy: mã hóa AES-GCM
/// trên đĩa. Khóa nằm trong Keychain nên chép riêng tệp cài đặt đi thì không đọc được.
enum SecretBox {
    private static let service = "io.github.npst6.EV.settings-key"
    private static let account = "v1"

    /// `nil` khi Keychain bị khóa hoặc bị từ chối.
    static let key: SymmetricKey? = loadOrCreateKey(service: service)

    static func seal(_ data: Data, with key: SymmetricKey) -> String? {
        (try? AES.GCM.seal(data, using: key))?.combined?.base64EncodedString()
    }

    static func open(_ text: String, with key: SymmetricKey) -> Data? {
        guard let data = Data(base64Encoded: text), let box = try? AES.GCM.SealedBox(combined: data) else { return nil }
        return try? AES.GCM.open(box, using: key)
    }

    static func loadOrCreateKey(service: String) -> SymmetricKey? {
        let query: [CFString: Any] = [
            kSecClass: kSecClassGenericPassword,
            kSecAttrService: service,
            kSecAttrAccount: account,
        ]
        var found: CFTypeRef?
        let status = SecItemCopyMatching(query.merging([kSecReturnData: true]) { $1 } as CFDictionary, &found)
        if status == errSecSuccess, let data = found as? Data, data.count == 32 {
            return SymmetricKey(data: data)
        }
        // Chỉ tạo khi chắc chắn chưa có: bị từ chối mà tạo khóa mới là mất đường đọc dữ liệu cũ.
        guard status == errSecItemNotFound else { return nil }
        let key = SymmetricKey(size: .bits256)
        let item = query.merging([
            kSecValueData: key.withUnsafeBytes { Data($0) },
            kSecAttrLabel: "EnVi",
        ]) { $1 }
        return SecItemAdd(item as CFDictionary, nil) == errSecSuccess ? key : nil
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
    /// Bản mã hóa chưa mở được, ví dụ Keychain đang khóa: giữ nguyên để lần sau mở, không ghi đè.
    var locked: String?

    init() {}

    init(from decoder: Decoder, key: @autoclosure () -> SymmetricKey?) throws {
        let c = try decoder.container(keyedBy: Key.self)
        let blobs = try [Key.sealed, .locked].compactMap { try c.decodeIfPresent(String.self, forKey: $0) }
        // Tệp của bản cũ để chữ thường.
        settings = try PrivateSettings(from: decoder)
        guard !blobs.isEmpty else { return }
        let key = key()
        for blob in blobs {
            if let key = key, let data = SecretBox.open(blob, with: key),
               let opened = try? JSONDecoder().decode(PrivateSettings.self, from: data) {
                settings.fill(from: opened)
            } else {
                locked = blob
            }
        }
    }

    func encode(to encoder: Encoder, key: @autoclosure () -> SymmetricKey?) throws {
        var c = encoder.container(keyedBy: Key.self)
        try c.encodeIfPresent(locked, forKey: .locked)
        guard !settings.isEmpty else { return }
        if let key = key(), let blob = SecretBox.seal(try JSONEncoder().encode(settings), with: key) {
            try c.encode(blob, forKey: .sealed)
        } else {
            // Không có khóa thì thà để chữ thường (tệp chỉ chủ máy đọc được) còn hơn mất gõ tắt.
            try settings.encode(to: encoder)
        }
    }

    /// Tệp còn phần riêng tư chưa mã hóa hay không.
    static func isPlain(_ data: Data) -> Bool {
        guard let plain = try? JSONDecoder().decode(PrivateSettings.self, from: data) else { return false }
        return !plain.isEmpty
    }
}
