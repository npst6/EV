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
            autoCapitalize: false, quickTyping: false, macroInEnglish: false, toggleSound: false,
            wStandaloneUHorn: true, quitRivals: true, macroEnabled: true, badgeStyle: 0, remoteMode: 0,
            autoUpdate: true, toggleHotkey: "ctrl+shift", uiLanguage: lang, appearanceMode: mode,
            macros: ["hn": "Ha Noi", "kg": "Dear"], bypassApps: ["com.apple.Terminal"]
        )
    }

    static func visibleViews(_ view: NSView) -> [NSView] {
        view.isHidden ? [] : [view] + view.subviews.flatMap(visibleViews)
    }

    static func text(of view: NSView) -> String? {
        if let field = view as? NSTextField { return field.stringValue.isEmpty ? field.placeholderString : field.stringValue }
        if let popup = view as? NSPopUpButton { return popup.itemTitles.joined(separator: " | ") }
        if let button = view as? NSButton { return button.title }
        if let segments = view as? NSSegmentedControl {
            return (0..<segments.segmentCount).compactMap { segments.label(forSegment: $0) }.joined(separator: " | ")
        }
        return nil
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
        if shots != nil { drawAsActiveWindow() }
        NSApp.applicationIconImage = NSImage(contentsOfFile: "macos/EnViMenuBarApp/Assets/AppIcon-1024.png")
        for lang in ["vi", "en"] {
            for mode in [UInt8(1), 2] {
                let name = "\(lang)-\(mode == 1 ? "sang" : "toi")"
                let controller = EnViPreferencesWindowController(state: state(lang, mode), onApply: { _ in })
                guard let window = controller.window, let content = window.contentView else { continue }
                window.appearance = NSAppearance(named: mode == 1 ? .aqua : .darkAqua)
                for tab in 1...5 {
                    if let key = NSEvent.keyEvent(
                        with: .keyDown, location: .zero, modifierFlags: .command, timestamp: 0,
                        windowNumber: window.windowNumber, context: nil, characters: "\(tab)",
                        charactersIgnoringModifiers: "\(tab)", isARepeat: false, keyCode: 0
                    ) { _ = window.performKeyEquivalent(with: key) }
                    content.layoutSubtreeIfNeeded()
                    RunLoop.current.run(until: Date().addingTimeInterval(0.15))
                    if content.bounds.size != NSSize(width: 820, height: 580) {
                        failures.insert("\(name) trang \(tab): cửa sổ thành \(content.bounds.size)")
                    }
                    // Thẻ phải thẳng mép giữa mọi trang, kể cả khi thanh cuộn chiếm chỗ.
                    for card in visibleViews(content).compactMap({ $0 as? EnViGroupedCardView }) {
                        let box = card.convert(card.bounds, to: content)
                        if abs(box.minX - 228) > 0.5 || abs(box.width - 568) > 0.5 {
                            failures.insert("\(name) trang \(tab): thẻ lệch, x \(box.minX) rộng \(box.width)")
                        }
                    }
                    for cell in visibleViews(content).compactMap({ $0 as? CardListCell }) {
                        let left = cell.convert(cell.bounds, to: content).minX
                        if abs(left - 228) > 0.5 { failures.insert("\(name) trang \(tab): hàng danh sách thụt lệch, x \(left)") }
                    }
                    for view in visibleViews(content) {
                        guard let label = text(of: view), !label.isEmpty else { continue }
                        let need = view.intrinsicContentSize.width
                        if need > 0, view.frame.width + 1 < need {
                            failures.insert("\(name) trang \(tab): cắt chữ '\(label)' (\(view.frame.width) < \(need))")
                        }
                        if lang == "en", hasVietnamese(withoutSamples(label)) {
                            failures.insert("\(name) trang \(tab): còn tiếng Việt '\(label)'")
                        }
                    }
                    if let shots { save(content, mode, "\(shots)/\(name)-\(tab).png") }
                }
            }
        }
        failures.sorted().forEach { print("FAIL \($0)") }
        if !failures.isEmpty { exit(1) }
        print("SETTINGS_OK")
    }

    /// Cửa sổ chụp nằm ngầm nên công tắc vẽ màu xám. Khi chụp thì báo là cửa sổ đang dùng để thấy màu thật.
    static func drawAsActiveWindow() {
        let yes: @convention(block) (AnyObject) -> Bool = { _ in true }
        for name in ["isKeyWindow", "isMainWindow", "hasKeyAppearance", "hasMainAppearance", "_hasActiveAppearance", "_hasActiveControls"] {
            guard let method = class_getInstanceMethod(NSWindow.self, NSSelectorFromString(name)) else { continue }
            method_setImplementation(method, imp_implementationWithBlock(yes))
        }
    }

    static func save(_ view: NSView, _ mode: UInt8, _ path: String) {
        guard let image = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return }
        view.effectiveAppearance.performAsCurrentDrawingAppearance { view.cacheDisplay(in: view.bounds, to: image) }
        try? image.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
    }
}
