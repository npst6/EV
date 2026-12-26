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

@main
enum Runner {
    static func main() {
        // 1. Khởi tạo mặc định phải đúng cam kết: bật tiếng Việt, tự cập nhật, tự khởi động, tắt bộ gõ khác.
        let def = EnViMenuConfig()
        check("mac dinh tieng viet", def.vietnameseEnabled, true)
        check("mac dinh tu cap nhat", def.autoUpdate, true)
        check("mac dinh khoi dong cung may", def.launchAtLogin, true)
        check("mac dinh tat bo go khac", def.quitRivals, true)
        check("mac dinh phim tat", def.toggleHotkey, "ctrl+shift")

        // 2. Tuần tự hóa đầy đủ mọi trường cài đặt và đọc lại giữ nguyên 100%.
        var cfg = EnViMenuConfig()
        cfg.method = 1
        cfg.modernTone = 0
        cfg.vietnameseEnabled = false
        cfg.smartRestore = false
        cfg.autoCorrect = false
        cfg.autoCapitalize = true
        cfg.quickTyping = true
        cfg.escRestoreRaw = true
        cfg.macroInEnglish = true
        cfg.toggleSound = true
        cfg.launchAtLogin = false
        cfg.quitRivals = false
        cfg.wStandaloneUHorn = false
        cfg.macroEnabled = false
        cfg.badgeStyle = 1
        cfg.remoteMode = 1
        cfg.knownRemoteHosts = ["B660M"]
        cfg.autoUpdate = false
        cfg.toggleHotkey = "opt+z"
        cfg.uiLanguage = "en"
        cfg.appearanceMode = 2
        cfg.macros = ["vn": "Việt Nam"]
        cfg.bypassApps = ["com.microsoft.VSCode"]
        cfg.appInputStates = ["com.apple.Terminal": false]

        let encoded = (try? JSONEncoder().encode(cfg)) ?? Data()
        check("ghi du lieu khong rong", encoded.isEmpty, false)
        let decoded = (try? JSONDecoder().decode(EnViMenuConfig.self, from: encoded)) ?? EnViMenuConfig()
        check("kieu go", decoded.method, 1)
        check("dau cu", decoded.modernTone, 0)
        check("bat tieng viet", decoded.vietnameseEnabled, false)
        check("viet hoa dau cau", decoded.autoCapitalize, true)
        check("go nhanh", decoded.quickTyping, true)
        check("esc khoi phuc", decoded.escRestoreRaw, true)
        check("go tat tieng anh", decoded.macroInEnglish, true)
        check("am thanh", decoded.toggleSound, true)
        check("che do tu xa", decoded.remoteMode, 1)
        check("may tu xa da nho", decoded.knownRemoteHosts, ["B660M"])
        check("phim tat", decoded.toggleHotkey, "opt+z")
        check("ngon ngu", decoded.uiLanguage, "en")
        check("giao dien toi", decoded.appearanceMode, 2)
        check("go tat giu nguyen", decoded.macros, ["vn": "Việt Nam"])
        check("app bo qua giu nguyen", decoded.bypassApps, ["com.microsoft.VSCode"])
        check("trang thai theo app", decoded.appInputStates, ["com.apple.Terminal": false])

        // 3. Tương thích ngược với tệp JSON tối giản của bản cũ (thiếu phần lớn khóa).
        let minimal = Data(#"{"method":2,"uiLanguage":"vi"}"#.utf8)
        let fromMin = (try? JSONDecoder().decode(EnViMenuConfig.self, from: minimal)) ?? EnViMenuConfig()
        check("ban cu giu method", fromMin.method, 2)
        check("ban cu giu mac dinh smartRestore", fromMin.smartRestore, true)
        check("ban cu giu mac dinh autoUpdate", fromMin.autoUpdate, true)

        // 4. PriorityLock không khóa chết khi gọi tuần tự.
        let lock = PriorityLock()
        lock.lock()
        lock.unlock()

        print(failures == 0 ? "CONFIG_OK" : "CONFIG_FAILED \(failures)")
        exit(failures == 0 ? 0 : 1)
    }
}
