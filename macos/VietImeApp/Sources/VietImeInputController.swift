// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import Cocoa
import InputMethodKit

private struct EVConfig: Codable {
    var method: UInt8 = 0      // 0 = Telex, 1 = VNI, 2 = VIQR
    var modernTone: UInt8 = 1  // 1 = Modern (hoà), 0 = Classic (hòa)
    var vietnameseEnabled: Bool = true
    var toggleHotkey: String = "ctrl+opt+e"
    var macros: [String: String] = [:]
    var bypassApps: [String] = []

    static var fileURL: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Application Support")
        return base.appendingPathComponent("EV", isDirectory: true).appendingPathComponent("config.json")
    }

    static func load() -> EVConfig {
        guard let data = try? Data(contentsOf: fileURL),
              let decoded = try? JSONDecoder().decode(EVConfig.self, from: data) else {
            return EVConfig()
        }
        return decoded
    }

    func save() {
        let dir = Self.fileURL.deletingLastPathComponent()
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        if let data = try? JSONEncoder().encode(self) {
            try? data.write(to: Self.fileURL, options: .atomic)
        }
    }
}

/// Native macOS `IMKInputController` host bridging keystrokes to `adapter-mac` (`libadapter_mac.a`).
@objc(VietImeInputController)
final class VietImeInputController: IMKInputController {
    private var handle: OpaquePointer?
    private var config: EVConfig = EVConfig.load()
    private var prefsWindow: EVPreferencesWindowController?

    override init!(server: IMKServer!, delegate: Any!, client inputClient: Any!) {
        super.init(server: server, delegate: delegate, client: inputClient)
        self.handle = vietime_mac_new(config.method, config.modernTone)
        loadMacrosIntoEngine()
        syncFocus(client: inputClient)
    }

    deinit {
        if let h = handle {
            vietime_mac_free(h)
            handle = nil
        }
    }

    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        syncFocus(client: sender)
    }

    override func deactivateServer(_ sender: Any!) {
        commitComposition(sender)
        syncFocus(client: sender)
        super.deactivateServer(sender)
    }

    override func commitComposition(_ sender: Any!) {
        guard let client = sender as? IMKTextInput else { return }
        let marked = client.markedRange()
        if marked.location != NSNotFound && marked.length > 0 {
            client.setMarkedText(
                "",
                selectionRange: NSRange(location: 0, length: 0),
                replacementRange: NSRange(location: NSNotFound, length: NSNotFound)
            )
        }
        syncFocus(client: sender)
    }

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event = event, event.type == .keyDown else {
            return false
        }
        // Customizable global toggle hotkey (default: Ctrl+Option+E)
        let mods = event.modifierFlags.intersection([.control, .option, .shift, .command])
        let expectedMods: NSEvent.ModifierFlags = switch config.toggleHotkey {
        case "ctrl+shift+e": [.control, .shift]
        case "cmd+shift+e": [.command, .shift]
        default: [.control, .option]
        }
        if mods == expectedMods, event.charactersIgnoringModifiers?.lowercased() == "e" {
            config.vietnameseEnabled.toggle()
            config.save()
            commitComposition(sender)
            return true
        }
        if !config.vietnameseEnabled {
            return false
        }
        if let clientBundle = (sender as? IMKTextInput)?.bundleIdentifier(),
           config.bypassApps.contains(where: { $0.caseInsensitiveCompare(clientBundle) == .orderedSame }) {
            return false
        }
        guard let h = handle, let client = sender as? IMKTextInput else {
            return false
        }

        let unicodeScalar: UInt32 = event.characters?.unicodeScalars.first?.value ?? 0
        let timestampMs = UInt64(max(0, event.timestamp * 1000.0))

        let result = vietime_mac_handle_key(
            h,
            event.keyCode,
            UInt64(event.modifierFlags.rawValue),
            unicodeScalar,
            timestampMs,
            0,
            0
        )
        defer {
            if result.text_utf8 != nil {
                vietime_mac_free_string(result.text_utf8)
            }
        }

        let notFoundRange = NSRange(location: NSNotFound, length: NSNotFound)

        switch result.kind {
        case VIETIME_MAC_PASS_THROUGH:
            return false

        case VIETIME_MAC_HANDLED_NO_OP:
            return true

        case VIETIME_MAC_SET_MARKED_TEXT:
            let text = result.text_utf8.map { String(cString: $0) } ?? ""
            let attr = NSAttributedString(
                string: text,
                attributes: [.underlineStyle: NSUnderlineStyle.single.rawValue]
            )
            client.setMarkedText(
                attr,
                selectionRange: NSRange(location: result.cursor_chars, length: 0),
                replacementRange: notFoundRange
            )
            return true

        case VIETIME_MAC_INSERT_TEXT:
            let text = result.text_utf8.map { String(cString: $0) } ?? ""
            client.insertText(text, replacementRange: notFoundRange)
            return true

        case VIETIME_MAC_UNMARK_TEXT:
            client.setMarkedText(
                "",
                selectionRange: NSRange(location: 0, length: 0),
                replacementRange: notFoundRange
            )
            return true

        case VIETIME_MAC_YIELD_TO_APP:
            client.setMarkedText(
                "",
                selectionRange: NSRange(location: 0, length: 0),
                replacementRange: notFoundRange
            )
            return false

        default:
            return false
        }
    }

    override func menu() -> NSMenu! {
        let menu = NSMenu(title: "EV")

        let toggleItem = NSMenuItem(
            title: config.vietnameseEnabled ? "Trạng thái: Tiếng Việt [V]" : "Trạng thái: Tiếng Anh [E]",
            action: #selector(toggleVietnamese(_:)),
            keyEquivalent: ""
        )
        toggleItem.target = self
        toggleItem.state = config.vietnameseEnabled ? .on : .off
        menu.addItem(toggleItem)

        menu.addItem(NSMenuItem.separator())

        let telexItem = NSMenuItem(
            title: "Kiểu gõ: Telex",
            action: #selector(selectTelex(_:)),
            keyEquivalent: ""
        )
        telexItem.target = self
        telexItem.state = config.method == 0 ? .on : .off
        menu.addItem(telexItem)

        let vniItem = NSMenuItem(
            title: "Kiểu gõ: VNI",
            action: #selector(selectVni(_:)),
            keyEquivalent: ""
        )
        vniItem.target = self
        vniItem.state = config.method == 1 ? .on : .off
        menu.addItem(vniItem)

        menu.addItem(NSMenuItem.separator())

        let toneItem = NSMenuItem(
            title: "Đặt dấu kiểu mới (hoà, khoẻ, thuý)",
            action: #selector(toggleTonePlacement(_:)),
            keyEquivalent: ""
        )
        toneItem.target = self
        toneItem.state = config.modernTone != 0 ? .on : .off
        menu.addItem(toneItem)

        menu.addItem(NSMenuItem.separator())

        let diagItem = NSMenuItem(
            title: "Xuất log chẩn đoán ẩn danh (Desktop)",
            action: #selector(exportRedactedDiagnostics(_:)),
            keyEquivalent: ""
        )
        diagItem.target = self
        menu.addItem(diagItem)

        let prefsItem = NSMenuItem(
            title: "Cài đặt EV…",
            action: #selector(openPreferences(_:)),
            keyEquivalent: ""
        )
        prefsItem.target = self
        menu.addItem(prefsItem)

        return menu
    }

    @objc private func openPreferences(_ sender: Any?) {
        let controller = EVPreferencesWindowController(
            method: config.method,
            modernTone: config.modernTone,
            enabled: config.vietnameseEnabled,
            launchAtLogin: true,
            toggleHotkey: config.toggleHotkey,
            macros: config.macros,
            bypassApps: config.bypassApps
        ) { [weak self] method, modernTone, enabled, _, hotkey, macros, bypass in
            guard let self = self else { return }
            self.config.method = method
            self.config.modernTone = modernTone
            self.config.vietnameseEnabled = enabled
            self.config.toggleHotkey = hotkey
            self.config.macros = macros
            self.config.bypassApps = bypass
            self.applyAndSaveConfig()
            self.loadMacrosIntoEngine()
        }
        self.prefsWindow = controller
        controller.showWindow(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    @objc private func toggleVietnamese(_ sender: Any?) {
        config.vietnameseEnabled.toggle()
        config.save()
    }

    @objc private func selectTelex(_ sender: Any?) {
        config.method = 0
        applyAndSaveConfig()
    }

    @objc private func selectVni(_ sender: Any?) {
        config.method = 1
        applyAndSaveConfig()
    }

    @objc private func toggleTonePlacement(_ sender: Any?) {
        config.modernTone = config.modernTone == 0 ? 1 : 0
        applyAndSaveConfig()
    }

    @objc private func exportRedactedDiagnostics(_ sender: Any?) {
        guard let h = handle, let ptr = vietime_mac_export_diagnostics_json(h) else { return }
        defer { vietime_mac_free_string(ptr) }
        let json = String(cString: ptr)
        let outURL = URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Desktop/ev-diagnostics.json")
        try? json.write(to: outURL, atomically: true, encoding: .utf8)
    }

    private func applyAndSaveConfig() {
        if let h = handle {
            vietime_mac_set_config(h, config.method, config.modernTone)
        }
        config.save()
    }

    private func loadMacrosIntoEngine() {
        guard let h = handle else { return }
        for (k, v) in config.macros {
            k.withCString { kPtr in
                v.withCString { vPtr in
                    _ = vietime_mac_add_macro(h, kPtr, vPtr)
                }
            }
        }
    }

    private func syncFocus(client: Any?) {
        guard let h = handle else { return }
        let bundleId = (client as? IMKTextInput)?.bundleIdentifier() ?? ""
        let className = client.map { String(describing: type(of: $0)) } ?? "IMKTextInput"
        bundleId.withCString { bPtr in
            className.withCString { cPtr in
                _ = vietime_mac_focus_changed(h, bPtr, cPtr)
            }
        }
    }
}
