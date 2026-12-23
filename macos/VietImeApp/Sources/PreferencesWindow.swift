import Cocoa

/// Full AppKit Preferences window for `EV.app` (100% offline, edits `config.json`).
/// Supports: Enable/Disable, Input Method, Tone Placement, Toggle Hotkey, Macros, and App Bypass list.
final class EVPreferencesWindowController: NSWindowController {
    private var methodPopUp: NSPopUpButton?
    private var hotkeyPopUp: NSPopUpButton?
    private var modernToneCheck: NSButton?
    private var enabledCheck: NSButton?
    private var macrosTextView: NSTextView?
    private var bypassTextView: NSTextView?
    private var onSave: ((UInt8, UInt8, Bool, String, [String: String], [String]) -> Void)?

    convenience init(
        method: UInt8,
        modernTone: UInt8,
        enabled: Bool,
        toggleHotkey: String,
        macros: [String: String],
        bypassApps: [String],
        onSave: @escaping (UInt8, UInt8, Bool, String, [String: String], [String]) -> Void
    ) {
        let win = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 460, height: 420),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        win.title = "Cài đặt EV (100% Offline)"
        win.center()
        win.level = .floating
        self.init(window: win)
        self.onSave = onSave
        setupUI(
            method: method,
            modernTone: modernTone,
            enabled: enabled,
            toggleHotkey: toggleHotkey,
            macros: macros,
            bypassApps: bypassApps
        )
    }

    private func setupUI(
        method: UInt8,
        modernTone: UInt8,
        enabled: Bool,
        toggleHotkey: String,
        macros: [String: String],
        bypassApps: [String]
    ) {
        guard let content = window?.contentView else { return }

        let enabledBtn = NSButton(checkboxWithTitle: "Bật gõ tiếng Việt [V]", target: self, action: #selector(applyChanges))
        enabledBtn.frame = NSRect(x: 20, y: 376, width: 420, height: 22)
        enabledBtn.state = enabled ? .on : .off
        content.addSubview(enabledBtn)
        self.enabledCheck = enabledBtn

        let methodLabel = NSTextField(labelWithString: "Kiểu gõ:")
        methodLabel.frame = NSRect(x: 20, y: 340, width: 110, height: 20)
        content.addSubview(methodLabel)

        let popup = NSPopUpButton(frame: NSRect(x: 135, y: 336, width: 300, height: 26), pullsDown: false)
        popup.addItems(withTitles: ["Telex (mở rộng)", "VNI", "VIQR"])
        popup.selectItem(at: Int(min(method, 2)))
        popup.target = self
        popup.action = #selector(applyChanges)
        content.addSubview(popup)
        self.methodPopUp = popup

        let hkLabel = NSTextField(labelWithString: "Phím tắt V/E:")
        hkLabel.frame = NSRect(x: 20, y: 304, width: 110, height: 20)
        content.addSubview(hkLabel)

        let hkPopup = NSPopUpButton(frame: NSRect(x: 135, y: 300, width: 300, height: 26), pullsDown: false)
        let hotkeys = ["ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
        hkPopup.addItems(withTitles: ["Ctrl + Option + E", "Ctrl + Shift + E", "Cmd + Shift + E"])
        if let idx = hotkeys.firstIndex(of: toggleHotkey) {
            hkPopup.selectItem(at: idx)
        }
        hkPopup.target = self
        hkPopup.action = #selector(applyChanges)
        content.addSubview(hkPopup)
        self.hotkeyPopUp = hkPopup

        let toneBtn = NSButton(checkboxWithTitle: "Đặt dấu kiểu mới (hoà, khoẻ, thuý)", target: self, action: #selector(applyChanges))
        toneBtn.frame = NSRect(x: 20, y: 268, width: 420, height: 22)
        toneBtn.state = modernTone != 0 ? .on : .off
        content.addSubview(toneBtn)
        self.modernToneCheck = toneBtn

        let macroLabel = NSTextField(labelWithString: "Gõ tắt (mỗi dòng `từ=nội dung`, vd: vn=Việt Nam):")
        macroLabel.frame = NSRect(x: 20, y: 238, width: 420, height: 18)
        macroLabel.font = NSFont.systemFont(ofSize: 12, weight: .medium)
        content.addSubview(macroLabel)

        let macroScroll = NSScrollView(frame: NSRect(x: 20, y: 158, width: 420, height: 74))
        macroScroll.borderType = .bezelBorder
        macroScroll.hasVerticalScroller = true
        let macroTv = NSTextView(frame: macroScroll.bounds)
        macroTv.font = NSFont.monospacedSystemFont(ofSize: 12, weight: .regular)
        macroTv.string = macros.sorted(by: { $0.key < $1.key }).map { "\($0.key)=\($0.value)" }.joined(separator: "\n")
        macroScroll.documentView = macroTv
        content.addSubview(macroScroll)
        self.macrosTextView = macroTv

        let bypassLabel = NSTextField(labelWithString: "App tự bỏ qua / Bypass (mỗi dòng 1 Bundle ID, vd: com.apple.Terminal):")
        bypassLabel.frame = NSRect(x: 20, y: 132, width: 420, height: 18)
        bypassLabel.font = NSFont.systemFont(ofSize: 12, weight: .medium)
        content.addSubview(bypassLabel)

        let bypassScroll = NSScrollView(frame: NSRect(x: 20, y: 58, width: 420, height: 68))
        bypassScroll.borderType = .bezelBorder
        bypassScroll.hasVerticalScroller = true
        let bypassTv = NSTextView(frame: bypassScroll.bounds)
        bypassTv.font = NSFont.monospacedSystemFont(ofSize: 12, weight: .regular)
        bypassTv.string = bypassApps.joined(separator: "\n")
        bypassScroll.documentView = bypassTv
        content.addSubview(bypassScroll)
        self.bypassTextView = bypassTv

        let saveBtn = NSButton(title: "Lưu cấu hình", target: self, action: #selector(applyChanges))
        saveBtn.bezelStyle = .rounded
        saveBtn.frame = NSRect(x: 320, y: 16, width: 120, height: 30)
        content.addSubview(saveBtn)

        let info = NSTextField(labelWithString: "~/Library/Application Support/EV/config.json")
        info.frame = NSRect(x: 20, y: 20, width: 290, height: 18)
        info.font = NSFont.systemFont(ofSize: 11)
        info.textColor = .secondaryLabelColor
        content.addSubview(info)
    }

    @objc private func applyChanges() {
        let method = UInt8(max(0, methodPopUp?.indexOfSelectedItem ?? 0))
        let modern: UInt8 = (modernToneCheck?.state == .on) ? 1 : 0
        let enabled = (enabledCheck?.state == .on)
        let hotkeys = ["ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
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

        onSave?(method, modern, enabled, hotkey, macros, bypass)
    }
}
