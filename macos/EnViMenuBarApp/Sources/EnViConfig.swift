// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Cấu hình lưu trữ cục bộ (`config.json` + bản sao lưu `config.json.bak`) và khóa cho mượn ưu tiên trên macOS.

import CryptoKit
import Darwin
import Foundation

/// Cấu hình người dùng trên macOS: lưu nguyên tử với quyền `0600` và mã hóa AES-GCM phần riêng tư.
struct EnViMenuConfig: Codable {
    var method: UInt8 = 0 // 0=Telex, 1=VNI, 2=VIQR
    var modernTone: UInt8 = 1
    var vietnameseEnabled: Bool = true
    var smartRestore: Bool = true
    var autoCorrect: Bool = true
    var autoCapitalize: Bool = false
    var quickTyping: Bool = false
    var escRestoreRaw: Bool = false
    var macroInEnglish: Bool = false
    var toggleSound: Bool = false
    /// Ghi ý người dùng, để bản cập nhật / dọn máy làm mất mục khởi động thì tự đăng ký lại.
    var launchAtLogin: Bool = true
    /// Chủ dự án chốt 25/12/2026: mặc định tự tắt bộ gõ khác, không hỏi.
    var quitRivals: Bool = true
    var wStandaloneUHorn: Bool = true
    var macroEnabled: Bool = true
    var badgeStyle: UInt8 = 0 // 0=Chữ V/E đơn sắc tối giản, 1=Chữ V/E có màu
    var remoteMode: UInt8 = 0 // 0=Tự nhường máy từ xa (mặc định), 1=Gõ trực tiếp từ máy này
    var knownRemoteHosts: [String] = []
    var autoUpdate: Bool = true
    var toggleHotkey: String = "ctrl+shift"
    var uiLanguage: String = "auto" // "auto" | "vi" | "en"
    var appearanceMode: UInt8 = 0 // 0=Hệ thống, 1=Sáng, 2=Tối
    private var stored = StoredPrivateSettings()
    var macros: [String: String] {
        get { stored.settings.macros }
        set { stored.settings.macros = newValue }
    }
    var bypassApps: [String] {
        get { stored.settings.bypassApps }
        set { stored.settings.bypassApps = newValue }
    }
    var appInputStates: [String: Bool] {
        get { stored.settings.appInputStates }
        set { stored.settings.appInputStates = newValue }
    }

    enum CodingKeys: String, CodingKey {
        case method, modernTone, vietnameseEnabled, smartRestore, autoCorrect, autoCapitalize, quickTyping, escRestoreRaw, macroInEnglish, toggleSound, launchAtLogin, quitRivals, wStandaloneUHorn, macroEnabled
        case badgeStyle, remoteMode, knownRemoteHosts, autoUpdate, toggleHotkey, uiLanguage, appearanceMode
    }

    init() {}

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        method = try c.decodeIfPresent(UInt8.self, forKey: .method) ?? 0
        modernTone = try c.decodeIfPresent(UInt8.self, forKey: .modernTone) ?? 1
        vietnameseEnabled = try c.decodeIfPresent(Bool.self, forKey: .vietnameseEnabled) ?? true
        smartRestore = try c.decodeIfPresent(Bool.self, forKey: .smartRestore) ?? true
        autoCorrect = try c.decodeIfPresent(Bool.self, forKey: .autoCorrect) ?? true
        autoCapitalize = try c.decodeIfPresent(Bool.self, forKey: .autoCapitalize) ?? false
        quickTyping = try c.decodeIfPresent(Bool.self, forKey: .quickTyping) ?? false
        escRestoreRaw = try c.decodeIfPresent(Bool.self, forKey: .escRestoreRaw) ?? false
        macroInEnglish = try c.decodeIfPresent(Bool.self, forKey: .macroInEnglish) ?? false
        toggleSound = try c.decodeIfPresent(Bool.self, forKey: .toggleSound) ?? false
        launchAtLogin = try c.decodeIfPresent(Bool.self, forKey: .launchAtLogin) ?? true
        quitRivals = try c.decodeIfPresent(Bool.self, forKey: .quitRivals) ?? true
        wStandaloneUHorn = try c.decodeIfPresent(Bool.self, forKey: .wStandaloneUHorn) ?? true
        macroEnabled = try c.decodeIfPresent(Bool.self, forKey: .macroEnabled) ?? true
        badgeStyle = try c.decodeIfPresent(UInt8.self, forKey: .badgeStyle) ?? 0
        remoteMode = try c.decodeIfPresent(UInt8.self, forKey: .remoteMode) ?? 0
        knownRemoteHosts = try c.decodeIfPresent([String].self, forKey: .knownRemoteHosts) ?? []
        autoUpdate = try c.decodeIfPresent(Bool.self, forKey: .autoUpdate) ?? true
        toggleHotkey = try c.decodeIfPresent(String.self, forKey: .toggleHotkey) ?? "ctrl+shift"
        uiLanguage = try c.decodeIfPresent(String.self, forKey: .uiLanguage) ?? "auto"
        appearanceMode = try c.decodeIfPresent(UInt8.self, forKey: .appearanceMode) ?? 0
        stored = try StoredPrivateSettings(from: decoder, key: SecretBox.key)
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(method, forKey: .method)
        try c.encode(modernTone, forKey: .modernTone)
        try c.encode(vietnameseEnabled, forKey: .vietnameseEnabled)
        try c.encode(smartRestore, forKey: .smartRestore)
        try c.encode(autoCorrect, forKey: .autoCorrect)
        try c.encode(autoCapitalize, forKey: .autoCapitalize)
        try c.encode(quickTyping, forKey: .quickTyping)
        try c.encode(escRestoreRaw, forKey: .escRestoreRaw)
        try c.encode(macroInEnglish, forKey: .macroInEnglish)
        try c.encode(toggleSound, forKey: .toggleSound)
        try c.encode(launchAtLogin, forKey: .launchAtLogin)
        try c.encode(quitRivals, forKey: .quitRivals)
        try c.encode(wStandaloneUHorn, forKey: .wStandaloneUHorn)
        try c.encode(macroEnabled, forKey: .macroEnabled)
        try c.encode(badgeStyle, forKey: .badgeStyle)
        try c.encode(remoteMode, forKey: .remoteMode)
        try c.encode(knownRemoteHosts, forKey: .knownRemoteHosts)
        try c.encode(autoUpdate, forKey: .autoUpdate)
        try c.encode(toggleHotkey, forKey: .toggleHotkey)
        try c.encode(uiLanguage, forKey: .uiLanguage)
        try c.encode(appearanceMode, forKey: .appearanceMode)
        try stored.encode(to: encoder, key: SecretBox.key)
    }

    static var fileURL: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Application Support")
        return base.appendingPathComponent("EV", isDirectory: true).appendingPathComponent("config.json")
    }

    static var backupFileURL: URL {
        fileURL.deletingLastPathComponent().appendingPathComponent("config.json.bak")
    }

    /// Nạp cấu hình từ `config.json`, tự động phục hồi từ `config.json.bak` nếu tệp chính bị hỏng/0 byte.
    static func load() -> EnViMenuConfig {
        if let data = try? Data(contentsOf: fileURL),
           !data.isEmpty,
           let decoded = try? JSONDecoder().decode(EnViMenuConfig.self, from: data) {
            return decoded
        }
        if let bakData = try? Data(contentsOf: backupFileURL),
           !bakData.isEmpty,
           let recovered = try? JSONDecoder().decode(EnViMenuConfig.self, from: bakData) {
            return recovered
        }
        return EnViMenuConfig()
    }

    private static let ioQueue = DispatchQueue(label: "io.github.npst6.ev.config-io", qos: .utility)

    /// Lưu cấu hình nguyên tử trên hàng đợi nền, duy trì bản sao lưu `.bak` và quyền chỉ chủ máy đọc (`0600`).
    func save() {
        let snapshot = self
        Self.ioQueue.async {
            let fm = FileManager.default
            let dir = Self.fileURL.deletingLastPathComponent()
            try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
            if let data = try? JSONEncoder().encode(snapshot), !data.isEmpty {
                if let prev = try? Data(contentsOf: Self.fileURL), !prev.isEmpty {
                    // Bản cũ còn để chữ thường thì không giữ lại, nếu không mã hóa tệp chính cũng như không.
                    let backup = StoredPrivateSettings.isPlain(prev) ? data : prev
                    try? backup.write(to: Self.backupFileURL, options: .atomic)
                    try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: Self.backupFileURL.path)
                }
                try? data.write(to: Self.fileURL, options: .atomic)
                try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: Self.fileURL.path)
            }
        }
    }
}

/// Khóa cho mượn ưu tiên (`os_unfair_lock`): luồng chính giữ khóa lúc máy quá tải được đẩy lên
/// bằng mức ưu tiên luồng bắt phím. `NSLock` không có tính chất này.
final class PriorityLock {
    private let raw: os_unfair_lock_t = {
        let pointer = os_unfair_lock_t.allocate(capacity: 1)
        pointer.initialize(to: os_unfair_lock())
        return pointer
    }()

    func lock() { os_unfair_lock_lock(raw) }
    func unlock() { os_unfair_lock_unlock(raw) }

    deinit {
        raw.deinitialize(count: 1)
        raw.deallocate()
    }
}
