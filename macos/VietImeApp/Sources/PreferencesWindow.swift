import Cocoa

/// Lightweight AppKit Preferences window for `EV.app` (100% offline, edits `config.json`).
final class EVPreferencesWindowController: NSWindowController {
    private var methodPopUp: NSPopUpButton?
    private var modernToneCheck: NSButton?
    private var enabledCheck: NSButton?
    private var onApply: ((UInt8, UInt8, Bool) -> Void)?

    convenience init(method: UInt8, modernTone: UInt8, enabled: Bool, onApply: @escaping (UInt8, UInt8, Bool) -> Void) {
        let win = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 380, height: 220),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        win.title = "Cài đặt EV (100% Offline)"
        win.center()
        win.level = .floating
        self.init(window: win)
        self.onApply = onApply
        setupUI(method: method, modernTone: modernTone, enabled: enabled)
    }

    private func setupUI(method: UInt8, modernTone: UInt8, enabled: Bool) {
        guard let content = window?.contentView else { return }

        let enabledBtn = NSButton(checkboxWithTitle: "Bật gõ tiếng Việt (Phím tắt: Ctrl+Option+E)", target: self, action: #selector(changed))
        enabledBtn.frame = NSRect(x: 24, y: 166, width: 332, height: 24)
        enabledBtn.state = enabled ? .on : .off
        content.addSubview(enabledBtn)
        self.enabledCheck = enabledBtn

        let methodLabel = NSTextField(labelWithString: "Kiểu gõ:")
        methodLabel.frame = NSRect(x: 24, y: 122, width: 80, height: 22)
        content.addSubview(methodLabel)

        let popup = NSPopUpButton(frame: NSRect(x: 110, y: 118, width: 240, height: 28), pullsDown: false)
        popup.addItems(withTitles: ["Telex (mở rộng)", "VNI", "VIQR"])
        popup.selectItem(at: Int(min(method, 2)))
        popup.target = self
        popup.action = #selector(changed)
        content.addSubview(popup)
        self.methodPopUp = popup

        let toneBtn = NSButton(checkboxWithTitle: "Đặt dấu kiểu mới (hoà, khoẻ, thuý)", target: self, action: #selector(changed))
        toneBtn.frame = NSRect(x: 24, y: 78, width: 332, height: 24)
        toneBtn.state = modernTone != 0 ? .on : .off
        content.addSubview(toneBtn)
        self.modernToneCheck = toneBtn

        let info = NSTextField(labelWithString: "Lưu tại: ~/Library/Application Support/EV/config.json")
        info.frame = NSRect(x: 24, y: 26, width: 332, height: 20)
        info.font = NSFont.systemFont(ofSize: 11)
        info.textColor = .secondaryLabelColor
        content.addSubview(info)
    }

    @objc private func changed() {
        let method = UInt8(max(0, methodPopUp?.indexOfSelectedItem ?? 0))
        let modern: UInt8 = (modernToneCheck?.state == .on) ? 1 : 0
        let enabled = (enabledCheck?.state == .on)
        onApply?(method, modern, enabled)
    }
}
