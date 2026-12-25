// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import CryptoKit
import Foundation

var failures = 0
func check<T: Equatable>(_ name: String, _ got: T, _ want: T) {
    if got != want {
        failures += 1
        print("FAIL \(name): got \(got), want \(want)")
    }
}

/// Khóa thử đặt ở biến toàn cục vì `Codable` không nhận tham số.
var testKey: SymmetricKey?

struct File: Codable {
    var stored = StoredPrivateSettings()
    init() {}
    init(from decoder: Decoder) throws { stored = try StoredPrivateSettings(from: decoder, key: testKey) }
    func encode(to encoder: Encoder) throws { try stored.encode(to: encoder, key: testKey) }
}

func write(_ file: File) -> Data { (try? JSONEncoder().encode(file)) ?? Data() }
func read(_ data: Data) -> File { (try? JSONDecoder().decode(File.self, from: data)) ?? File() }
func text(_ data: Data) -> String { String(decoding: data, as: UTF8.self) }

@main
enum Runner {
    static func main() {
        let mine = SymmetricKey(size: .bits256)
        testKey = mine
        var file = File()
        file.stored.settings.macros = ["dc": "12 Đường Thử"]
        file.stored.settings.bypassApps = ["com.example.a"]

        let saved = write(file)
        check("tep khong lo chu", text(saved).contains("Đường Thử") || text(saved).contains("com.example.a"), false)
        check("tep da ma hoa", StoredPrivateSettings.isPlain(saved), false)
        check("mo lai du", read(saved).stored.settings, file.stored.settings)
        check("hai lan ghi khac nhau", write(file) == saved, false)

        let old = Data(#"{"macros":{"vn":"Việt Nam"},"bypassApps":[],"appInputStates":{"com.example.b":false}}"#.utf8)
        check("tep ban cu", read(old).stored.settings.macros, ["vn": "Việt Nam"])
        check("tep ban cu la chu thuong", StoredPrivateSettings.isPlain(old), true)

        // Chưa lấy được chìa khóa: không được mất gõ tắt cũ, kể cả khi người dùng thêm từ mới lúc đó.
        testKey = nil
        var blocked = read(saved)
        check("khoa thi chua thay", blocked.stored.settings.macros, [:])
        blocked.stored.settings.macros = ["moi": "Từ mới"]
        let savedWhileBlocked = write(blocked)
        testKey = mine
        let back = read(savedWhileBlocked)
        check("mo khoa lai du ca hai", back.stored.settings.macros, ["dc": "12 Đường Thử", "moi": "Từ mới"])
        check("het phan khoa", back.stored.locked, nil)

        testKey = SymmetricKey(size: .bits256)
        check("khoa khac khong doc duoc", read(saved).stored.settings.isEmpty, true)
        check("khoa khac van giu ban goc", read(saved).stored.locked == nil, false)
        var broken = Array(saved)
        broken[broken.count / 2] ^= 1
        testKey = mine
        check("tep bi sua thi tu choi", read(Data(broken)).stored.settings.isEmpty, true)
        check("rong thi khong ghi gi", text(write(File())), "{}")

        // Chìa khóa ở tệp: cập nhật bản mới không được hỏi lại Keychain, và không được tự tạo chìa mới
        // khi người dùng lỡ từ chối.
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("envi-khoa-\(UUID().uuidString)")
        let keyFile = folder.appendingPathComponent("EV/settings.key")
        var asked = 0
        let bytes: (SymmetricKey?) -> Data? = { $0?.withUnsafeBytes { Data($0) } }
        check("tu choi thi chua co chia", bytes(SecretBox.loadOrCreateKey(at: keyFile) { .refused }), nil)
        check("tu choi thi khong tao tep", FileManager.default.fileExists(atPath: keyFile.path), false)
        let former = Data(repeating: 7, count: 32)
        let moved = SecretBox.loadOrCreateKey(at: keyFile) { asked += 1; return .found(former) }
        let later = SecretBox.loadOrCreateKey(at: keyFile) { asked += 1; return .refused }
        check("lay lai chia cu", bytes(moved), former)
        check("lan sau van chia do", bytes(later), former)
        check("chi hoi mot lan", asked, 1)
        let mode = (try? FileManager.default.attributesOfItem(atPath: keyFile.path))?[.posixPermissions] as? Int
        check("chi chu may doc duoc", mode, 0o600)
        try? FileManager.default.removeItem(at: folder)
        let fresh = SecretBox.loadOrCreateKey(at: keyFile) { .none }
        check("may moi tu tao chia", fresh != nil, true)
        check("may moi nho chia", bytes(SecretBox.loadOrCreateKey(at: keyFile) { .refused }), bytes(fresh))
        try? FileManager.default.removeItem(at: folder)

        // KeyCache: nếu Keychain tạm khóa (.refused) ở lần đầu thì KHÔNG được chết `nil` vĩnh viễn.
        let cache = SecretBox.KeyCache()
        var lockedOut = true
        let recovered = SymmetricKey(size: .bits256)
        check("keychain khoa tam tra nil", bytes(cache.getOrLoad { lockedOut ? nil : recovered }), nil)
        lockedOut = false
        check("keychain mo khoa thi phuc hoi ngay", bytes(cache.getOrLoad { lockedOut ? nil : recovered }), bytes(recovered))
        lockedOut = true
        check("da phuc hoi thi giu trong cache", bytes(cache.getOrLoad { lockedOut ? nil : recovered }), bytes(recovered))

        print(failures == 0 ? "SECRET_OK" : "SECRET_FAILED \(failures)")
        exit(failures == 0 ? 0 : 1)
    }
}
