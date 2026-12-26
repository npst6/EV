// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Dựng cửa sổ Cài đặt ở mọi tổ hợp Việt / Anh, Sáng / Tối và soát lỗi hiển thị.
// Thêm một thư mục làm tham số thì chụp ảnh từng trang vào đó.

import Cocoa

@main
enum Runner {
    static var failures: Set<String> = []

    static func state(_ lang: String, _ mode: UInt8) -> EnViPrefsState {
        EnViPrefsState(
            enabled: true, launchAtLogin: true, method: 0, modernTone: true, smartRestore: true, autoCorrect: true,
            autoCapitalize: false, quickTyping: false, escRestoreRaw: false, macroInEnglish: false, toggleSound: false,
            wStandaloneUHorn: true, quitRivals: true, macroEnabled: true, badgeStyle: 0, remoteMode: 0,
            autoUpdate: true, toggleHotkey: "ctrl+shift", uiLanguage: lang, appearanceMode: mode,
            macros: ["hn": "Ha Noi", "kg": "Dear"], bypassApps: ["com.apple.Terminal"]
        )
    }

    /// Mọi chữ đang hiện, đọc qua cây trợ năng của chính cửa sổ (trình đọc màn hình cũng thấy đúng như vậy).
    static func labels(_ element: Any, depth: Int = 0) -> [String] {
        guard depth < 60, let node = element as? NSAccessibilityProtocol else { return [] }
        let own = [node.accessibilityLabel(), node.accessibilityTitle(), node.accessibilityValue() as? String].compactMap { $0 }
        return own + (node.accessibilityChildren() ?? []).flatMap { labels($0, depth: depth + 1) }
    }

    /// Tên ngôn ngữ và ví dụ gõ dấu thì bản tiếng Anh cũng phải có dấu.
    static func withoutSamples(_ text: String) -> String {
        ["Tiếng Việt", "Việt Nam", "hoà", "thuý", "hòa", "thúy", " â", " ư", "tư"]
            .reduce(text) { $0.replacingOccurrences(of: $1, with: "") }
    }

    static func hasVietnamese(_ text: String) -> Bool {
        text.lowercased().unicodeScalars.contains { ("\u{1EA0}"..."\u{1EF9}").contains($0) || "ăâđêôơưàáãèéìíòóõùúý".unicodeScalars.contains($0) }
    }

    static func main() {
        _ = NSApplication.shared
        NSApp.setActivationPolicy(.accessory)
        let shots = CommandLine.arguments.dropFirst().first
        NSApp.applicationIconImage = NSImage(contentsOfFile: "macos/EnViMenuBarApp/Assets/AppIcon-1024.png")
        for lang in ["vi", "en"] {
            for mode in [UInt8(1), 2] {
                let name = "\(lang)-\(mode == 1 ? "sang" : "toi")"
                let controller = EnViPreferencesWindowController(state: state(lang, mode), onApply: { _ in
                    failures.insert("\(name): mở cửa sổ mà cài đặt tự đổi")
                })
                guard let window = controller.window else { continue }
                if shots != nil { window.orderBack(nil) }
                for tab in 1...SettingsPage.allCases.count {
                    if let key = NSEvent.keyEvent(
                        with: .keyDown, location: .zero, modifierFlags: .command, timestamp: 0,
                        windowNumber: window.windowNumber, context: nil, characters: "\(tab)",
                        charactersIgnoringModifiers: "\(tab)", isARepeat: false, keyCode: 0
                    ) { _ = window.performKeyEquivalent(with: key) }
                    RunLoop.current.run(until: Date().addingTimeInterval(shots == nil ? 0.15 : 0.6))
                    let expected = SettingsPage.allCases[tab - 1].title(SettingsModel(state: state(lang, mode)))
                    // Máy CI chậm (26/12): trang chưa vẽ xong sau nhịp chờ đầu nên chỉ thấy 2 nhãn.
                    var texts = labels(window)
                    let deadline = Date().addingTimeInterval(3)
                    while !texts.contains(where: { $0.contains(expected) }), Date() < deadline {
                        RunLoop.current.run(until: Date().addingTimeInterval(0.05))
                        texts = labels(window)
                    }
                    if !texts.contains(where: { $0.contains(expected) }) {
                        failures.insert("\(name) trang \(tab): không thấy '\(expected)' trong \(texts.count) nhãn")
                    }
                    if lang == "en" {
                        for text in texts where hasVietnamese(withoutSamples(text)) {
                            failures.insert("\(name) trang \(tab): còn tiếng Việt '\(text)'")
                        }
                    }
                    if let shots { save(window, "\(shots)/\(name)-\(tab).png") }
                }
                window.close()
            }
        }
        let macros = ["vn": "Việt Nam", "url": "https://vidu.test"]
        if SettingsModel.parseMacros("# ghi chú\n" + SettingsModel.formatMacros(macros)) != macros {
            failures.insert("xuất rồi nhập lại gõ tắt bị khác")
        }
        failures.sorted().forEach { print("FAIL \($0)") }
        if !failures.isEmpty { exit(1) }
        print("SETTINGS_OK")
    }

    /// Chụp đúng thứ màn hình đang hiện, có cả kính. macOS cho app chụp cửa sổ của chính nó mà không cần quyền.
    static func save(_ window: NSWindow, _ path: String) {
        typealias Capture = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
        guard let symbol = dlsym(dlopen(nil, RTLD_NOW), "CGWindowListCreateImage") else { return }
        let capture = unsafeBitCast(symbol, to: Capture.self)
        guard let image = capture(.null, 8, UInt32(window.windowNumber), 1)?.takeRetainedValue() else { return }
        try? NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
    }
}
