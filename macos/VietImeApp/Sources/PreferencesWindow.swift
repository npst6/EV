import Cocoa

/// Apple macOS System Settings-style Preferences window built with pure AppKit Auto Layout:
/// native `NSSwitch` toggles, SF Symbols, rounded grouped cards, automatic Light/Dark mode.
final class EVPreferencesWindowController: NSWindowController {
    private var enabledSwitch: NSSwitch?
    private var launchAtLoginSwitch: NSSwitch?
    private var methodPopUp: NSPopUpButton?
    private var hotkeyPopUp: NSPopUpButton?
    private var modernToneSwitch: NSSwitch?
    private var macrosTextView: NSTextView?
    private var bypassTextView: NSTextView?
    private var savedLabel: NSTextField?
    private var onSave: ((UInt8, UInt8, Bool, Bool, String, [String: String], [String]) -> Void)?
    private var onExportDiag: (() -> Void)?

    convenience init(
        method: UInt8,
        modernTone: UInt8,
        enabled: Bool,
        launchAtLogin: Bool,
        toggleHotkey: String,
        macros: [String: String],
        bypassApps: [String],
        onSave: @escaping (UInt8, UInt8, Bool, Bool, String, [String: String], [String]) -> Void,
        onExportDiag: @escaping () -> Void = {}
    ) {
        let win = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 480, height: 536),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        win.title = "Cài đặt EV"
        win.titlebarAppearsTransparent = false
        win.backgroundColor = .windowBackgroundColor
        win.center()
        win.level = .floating
        self.init(window: win)
        self.onSave = onSave
        self.onExportDiag = onExportDiag
        buildAppleSettingsUI(
            method: method,
            modernTone: modernTone,
            enabled: enabled,
            launchAtLogin: launchAtLogin,
            toggleHotkey: toggleHotkey,
            macros: macros,
            bypassApps: bypassApps
        )
    }

    private func makeCard() -> NSBox {
        let box = NSBox()
        box.boxType = .custom
        box.cornerRadius = 10
        box.borderWidth = 1
        box.borderColor = .separatorColor
        box.fillColor = .controlBackgroundColor
        box.contentViewMargins = NSSize(width: 14, height: 10)
        box.translatesAutoresizingMaskIntoConstraints = false
        return box
    }

    private func makeRow(icon: String, title: String, control: NSView) -> NSStackView {
        let img = NSImageView()
        if let sym = NSImage(systemSymbolName: icon, accessibilityDescription: nil) {
            let cfg = NSImage.SymbolConfiguration(pointSize: 14, weight: .medium)
            img.image = sym.withSymbolConfiguration(cfg)
            img.contentTintColor = .controlAccentColor
        }
        img.translatesAutoresizingMaskIntoConstraints = false
        img.widthAnchor.constraint(equalToConstant: 20).isActive = true

        let label = NSTextField(labelWithString: title)
        label.font = NSFont.systemFont(ofSize: 13, weight: .regular)
        label.textColor = .labelColor

        let spacer = NSView()
        spacer.setContentHuggingPriority(.defaultLow, for: .horizontal)

        let row = NSStackView(views: [img, label, spacer, control])
        row.orientation = .horizontal
        row.alignment = .centerY
        row.spacing = 10
        row.translatesAutoresizingMaskIntoConstraints = false
        return row
    }

    private func makeDivider() -> NSBox {
        let div = NSBox()
        div.boxType = .separator
        div.translatesAutoresizingMaskIntoConstraints = false
        return div
    }

    private func makeSectionHeader(_ text: String) -> NSTextField {
        let lbl = NSTextField(labelWithString: text)
        lbl.font = NSFont.systemFont(ofSize: 12, weight: .semibold)
        lbl.textColor = .secondaryLabelColor
        lbl.translatesAutoresizingMaskIntoConstraints = false
        return lbl
    }

    private func buildAppleSettingsUI(
        method: UInt8,
        modernTone: UInt8,
        enabled: Bool,
        launchAtLogin: Bool,
        toggleHotkey: String,
        macros: [String: String],
        bypassApps: [String]
    ) {
        guard let content = window?.contentView else { return }

        let root = NSStackView()
        root.orientation = .vertical
        root.alignment = .leading
        root.spacing = 10
        root.edgeInsets = NSEdgeInsets(top: 16, left: 20, bottom: 16, right: 20)
        root.translatesAutoresizingMaskIntoConstraints = false
        content.addSubview(root)
        NSLayoutConstraint.activate([
            root.topAnchor.constraint(equalTo: content.topAnchor),
            root.bottomAnchor.constraint(equalTo: content.bottomAnchor),
            root.leadingAnchor.constraint(equalTo: content.leadingAnchor),
            root.trailingAnchor.constraint(equalTo: content.trailingAnchor),
        ])

        // Section 1: General (Apple grouped card)
        root.addArrangedSubview(makeSectionHeader("Cài đặt chung"))
        let generalCard = makeCard()
        let generalStack = NSStackView()
        generalStack.orientation = .vertical
        generalStack.alignment = .leading
        generalStack.spacing = 9
        generalStack.translatesAutoresizingMaskIntoConstraints = false

        let enSw = NSSwitch()
        enSw.state = enabled ? .on : .off
        enSw.target = self
        enSw.action = #selector(saveNow)
        self.enabledSwitch = enSw

        let loginSw = NSSwitch()
        loginSw.state = launchAtLogin ? .on : .off
        loginSw.target = self
        loginSw.action = #selector(saveNow)
        self.launchAtLoginSwitch = loginSw

        let methodPopup = NSPopUpButton(frame: .zero, pullsDown: false)
        methodPopup.addItems(withTitles: ["Telex (mở rộng)", "VNI", "VIQR"])
        methodPopup.selectItem(at: Int(min(method, 2)))
        methodPopup.target = self
        methodPopup.action = #selector(saveNow)
        methodPopup.widthAnchor.constraint(equalToConstant: 170).isActive = true
        self.methodPopUp = methodPopup

        let toneSw = NSSwitch()
        toneSw.state = modernTone != 0 ? .on : .off
        toneSw.target = self
        toneSw.action = #selector(saveNow)
        self.modernToneSwitch = toneSw

        let hkPopup = NSPopUpButton(frame: .zero, pullsDown: false)
        let hotkeys = ["opt+z", "ctrl+shift", "ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
        hkPopup.addItems(withTitles: [
            "Option + Z (mặc định)",
            "Control + Shift",
            "Control + Option + E",
            "Control + Shift + E",
            "Command + Shift + E",
        ])
        if let idx = hotkeys.firstIndex(of: toggleHotkey) {
            hkPopup.selectItem(at: idx)
        }
        hkPopup.target = self
        hkPopup.action = #selector(saveNow)
        hkPopup.widthAnchor.constraint(equalToConstant: 170).isActive = true
        self.hotkeyPopUp = hkPopup

        let rows: [NSView] = [
            makeRow(icon: "character.textbox", title: "Bật bộ gõ tiếng Việt", control: enSw),
            makeDivider(),
            makeRow(icon: "power", title: "Tự khởi động cùng hệ thống", control: loginSw),
            makeDivider(),
            makeRow(icon: "keyboard", title: "Kiểu gõ", control: methodPopup),
            makeDivider(),
            makeRow(icon: "textformat.abc.dottedunderline", title: "Đặt dấu kiểu mới (hoà, khoẻ, thuý)", control: toneSw),
            makeDivider(),
            makeRow(icon: "command", title: "Phím tắt chuyển V / E", control: hkPopup),
        ]
        for v in rows {
            generalStack.addArrangedSubview(v)
            v.widthAnchor.constraint(equalTo: generalStack.widthAnchor).isActive = true
        }
        generalCard.contentView = generalStack
        root.addArrangedSubview(generalCard)
        generalCard.widthAnchor.constraint(equalTo: root.widthAnchor, constant: -40).isActive = true

        // Section 2: Macros
        root.addArrangedSubview(makeSectionHeader("Bảng gõ tắt (mỗi dòng: từ=nội dung, vd: vn=Việt Nam)"))
        let macroScroll = NSScrollView()
        macroScroll.borderType = .bezelBorder
        macroScroll.hasVerticalScroller = true
        macroScroll.translatesAutoresizingMaskIntoConstraints = false
        macroScroll.heightAnchor.constraint(equalToConstant: 74).isActive = true
        let macroTv = NSTextView()
        macroTv.font = NSFont.monospacedSystemFont(ofSize: 12, weight: .regular)
        macroTv.isVerticallyResizable = true
        macroTv.autoresizingMask = [.width]
        macroTv.string = macros.sorted(by: { $0.key < $1.key }).map { "\($0.key)=\($0.value)" }.joined(separator: "\n")
        macroScroll.documentView = macroTv
        self.macrosTextView = macroTv
        root.addArrangedSubview(macroScroll)
        macroScroll.widthAnchor.constraint(equalTo: root.widthAnchor, constant: -40).isActive = true

        // Section 3: App Bypass
        root.addArrangedSubview(makeSectionHeader("Ứng dụng tự bỏ qua (mỗi dòng 1 Bundle ID, vd: com.apple.Terminal)"))
        let bypassScroll = NSScrollView()
        bypassScroll.borderType = .bezelBorder
        bypassScroll.hasVerticalScroller = true
        bypassScroll.translatesAutoresizingMaskIntoConstraints = false
        bypassScroll.heightAnchor.constraint(equalToConstant: 64).isActive = true
        let bypassTv = NSTextView()
        bypassTv.font = NSFont.monospacedSystemFont(ofSize: 12, weight: .regular)
        bypassTv.isVerticallyResizable = true
        bypassTv.autoresizingMask = [.width]
        bypassTv.string = bypassApps.joined(separator: "\n")
        bypassScroll.documentView = bypassTv
        self.bypassTextView = bypassTv
        root.addArrangedSubview(bypassScroll)
        bypassScroll.widthAnchor.constraint(equalTo: root.widthAnchor, constant: -40).isActive = true

        // Footer bar
        let exportBtn = NSButton(title: "Xuất log ẩn danh", target: self, action: #selector(exportClicked))
        exportBtn.bezelStyle = .rounded

        let saved = NSTextField(labelWithString: "")
        saved.font = NSFont.systemFont(ofSize: 12, weight: .medium)
        saved.textColor = .systemGreen
        self.savedLabel = saved

        let spacer = NSView()
        spacer.setContentHuggingPriority(.defaultLow, for: .horizontal)

        let saveBtn = NSButton(title: "Lưu cấu hình", target: self, action: #selector(saveNow))
        saveBtn.bezelStyle = .rounded
        saveBtn.keyEquivalent = "\r"

        let footer = NSStackView(views: [exportBtn, saved, spacer, saveBtn])
        footer.orientation = .horizontal
        footer.alignment = .centerY
        footer.spacing = 10
        footer.translatesAutoresizingMaskIntoConstraints = false
        root.addArrangedSubview(footer)
        footer.widthAnchor.constraint(equalTo: root.widthAnchor, constant: -40).isActive = true
    }

    @objc private func exportClicked() {
        onExportDiag?()
        savedLabel?.stringValue = "Đã xuất Desktop"
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.0) { [weak self] in
            self?.savedLabel?.stringValue = ""
        }
    }

    @objc private func saveNow() {
        let method = UInt8(max(0, methodPopUp?.indexOfSelectedItem ?? 0))
        let modern: UInt8 = (modernToneSwitch?.state == .on) ? 1 : 0
        let enabled = (enabledSwitch?.state == .on)
        let launchAtLogin = (launchAtLoginSwitch?.state == .on)
        let hotkeys = ["opt+z", "ctrl+shift", "ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
        let hkIdx = max(0, min(hotkeyPopUp?.indexOfSelectedItem ?? 0, hotkeys.count - 1))
        let hotkey = hotkeys[hkIdx]

        var macros: [String: String] = [:]
        for line in (macrosTextView?.string ?? "").split(separator: "\n") {
            let parts = line.split(separator: "=", maxSplits: 1)
            if parts.count == 2 {
                let k = parts[0].trimmingCharacters(in: .whitespaces)
                let v = parts[1].trimmingCharacters(in: .whitespaces)
                if !k.isEmpty && !v.isEmpty {
                    macros[k] = v
                }
            }
        }
        let bypass = (bypassTextView?.string ?? "")
            .split(separator: "\n")
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty }

        onSave?(method, modern, enabled, launchAtLogin, hotkey, macros, bypass)
        savedLabel?.stringValue = "✓ Đã lưu"
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [weak self] in
            self?.savedLabel?.stringValue = ""
        }
    }
}
