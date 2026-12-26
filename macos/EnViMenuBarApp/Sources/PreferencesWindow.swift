// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import ApplicationServices
import Cocoa
import SwiftUI

struct EnViPrefsState: Equatable {
    var enabled: Bool
    var launchAtLogin: Bool
    var method: UInt8
    var modernTone: Bool
    var smartRestore: Bool
    var autoCorrect: Bool
    var autoCapitalize: Bool
    var quickTyping: Bool
    var escRestoreRaw: Bool
    var macroInEnglish: Bool
    var toggleSound: Bool
    var wStandaloneUHorn: Bool
    var quitRivals: Bool
    var macroEnabled: Bool
    var badgeStyle: UInt8 // 0 = Minimal V/E glyph, 1 = Colored badge
    var remoteMode: UInt8 // 0 = PassThroughToRemote, 1 = LocalSafeCommit
    var autoUpdate: Bool
    var toggleHotkey: String
    var uiLanguage: String // "auto" | "vi" | "en"
    var appearanceMode: UInt8 // 0 = System, 1 = Light, 2 = Dark
    var macros: [String: String]
    var bypassApps: [String]
}

/// Bộ trợ giúp song ngữ Việt / Anh không phụ thuộc ngoài, mặc định theo ngôn ngữ macOS.
enum EnViL10n {
    static func isEnglish(_ setting: String) -> Bool {
        switch setting {
        case "en": return true
        case "vi": return false
        default:
            let pref = Locale.preferredLanguages.first?.lowercased() ?? "vi"
            return !pref.hasPrefix("vi")
        }
    }

    static func t(_ setting: String, vi: String, en: String) -> String {
        isEnglish(setting) ? en : vi
    }

    static func applyAppearance(_ mode: UInt8) {
        switch mode {
        case 1:
            NSApp.appearance = NSAppearance(named: .aqua)
        case 2:
            NSApp.appearance = NSAppearance(named: .darkAqua)
        default:
            NSApp.appearance = nil
        }
    }
}

/// Trạng thái của cửa sổ Cài đặt. Đổi mục nào là áp dụng ngay, không có nút Lưu.
final class SettingsModel: ObservableObject {
    @Published var state: EnViPrefsState {
        didSet {
            guard state != oldValue, !isSyncing else { return }
            if state.appearanceMode != oldValue.appearanceMode { EnViL10n.applyAppearance(state.appearanceMode) }
            onApply(state)
        }
    }
    @Published var page: SettingsPage? = .typing
    @Published var isTrusted = AXIsProcessTrusted()
    @Published var updateText = ""
    @Published var updateColor = Color.secondary
    @Published var isUpdating = false
    @Published var notice = ""

    var onApply: (EnViPrefsState) -> Void = { _ in }
    var onSaveTypingReport: () -> Void = {}
    var onConvertClipboard: (UInt8) -> Bool = { _ in false }
    var onCheckUpdates: () -> Void = {}
    private var isSyncing = false

    init(state: EnViPrefsState) { self.state = state }

    func L(_ vi: String, _ en: String) -> String { EnViL10n.t(state.uiLanguage, vi: vi, en: en) }

    /// Nhận thay đổi từ phím tắt hay menu mà không gửi ngược lại.
    func sync(enabled: Bool, method: UInt8) {
        isSyncing = true
        state.enabled = enabled
        state.method = method
        isSyncing = false
    }

    func convert(_ mode: UInt8, _ name: String) {
        show(onConvertClipboard(mode)
            ? L("Đã chuyển sang \(name), dán ra là dùng được", "Converted to \(name), ready to paste")
            : L("Chưa chép đoạn chữ nào", "No copied text to convert"))
    }

    private func show(_ text: String) {
        notice = text
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) { [weak self] in
            if self?.notice == text { self?.notice = "" }
        }
    }

    /// Mỗi dòng `từ tắt:nội dung`; dòng trống hoặc bắt đầu bằng `#` bỏ qua.
    static func parseMacros(_ text: String) -> [String: String] {
        var result: [String: String] = [:]
        for line in text.split(whereSeparator: \.isNewline) {
            guard !line.hasPrefix("#"), let colon = line.firstIndex(of: ":") else { continue }
            let key = line[..<colon].trimmingCharacters(in: .whitespaces)
            let value = line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
            if !key.isEmpty && !value.isEmpty { result[key] = value }
        }
        return result
    }

    static func formatMacros(_ macros: [String: String]) -> String {
        macros.keys.sorted().map { "\($0):\(macros[$0] ?? "")\n" }.joined()
    }

    func importMacros() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = false
        guard panel.runModal() == .OK, let url = panel.url else { return }
        let size = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? nil
        guard let size, size <= 1_000_000, let text = try? String(contentsOf: url, encoding: .utf8) else {
            alert(L("Không đọc được tệp (cần tệp chữ UTF-8, dưới 1 MB)", "Could not read the file (UTF-8 text under 1 MB)"))
            return
        }
        let incoming = Self.parseMacros(text)
        // Từ trùng lấy theo tệp nhập vào.
        state.macros.merge(incoming) { _, new in new }
        alert(incoming.isEmpty
            ? L("Tệp không có dòng nào dạng từ tắt:nội dung", "No shortcut:text lines found")
            : L("Đã nhập \(incoming.count) từ gõ tắt", "Imported \(incoming.count) shortcuts"))
    }

    func exportMacros() {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = "envi-go-tat.txt"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do {
            try Self.formatMacros(state.macros).write(to: url, atomically: true, encoding: .utf8)
        } catch {
            alert(L("Không ghi được tệp", "Could not write the file"))
        }
    }

    private func alert(_ message: String) {
        let alert = NSAlert()
        alert.messageText = message
        alert.runModal()
    }
}

/// ⌘1…⌘5 đổi trang, ⌘W hoặc Esc đóng.
private final class EnViSettingsWindow: NSWindow {
    var onSelectPage: ((Int) -> Void)?

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        // Loại `.capsLock` khỏi mask so sánh để `⌘W` và `⌘1…⌘5` vẫn hoạt động khi đang bật Caps Lock.
        let mods = event.modifierFlags.intersection(.deviceIndependentFlagsMask).subtracting(.capsLock)
        if mods == .command,
           let key = event.charactersIgnoringModifiers?.lowercased() {
            if key == "w" { close(); return true }
            if let number = Int(key), (1...SettingsPage.allCases.count).contains(number) {
                onSelectPage?(number - 1)
                return true
            }
        }
        return super.performKeyEquivalent(with: event)
    }

    override func cancelOperation(_ sender: Any?) { close() }
}

/// Cửa sổ Cài đặt dựng bằng khung giao diện của Apple (SwiftUI Form, NavigationSplitView): tự vẽ lại chỉ ra
/// "gần giống", còn dùng đúng khung thì kính, chữ, lề, đường kẻ luôn khớp bản macOS đang chạy (chốt 25/12/2026).
final class EnViPreferencesWindowController: NSWindowController, NSWindowDelegate {
    private let model: SettingsModel
    private let onWindowClose: () -> Void
    private var statusTimer: Timer?

    init(
        state: EnViPrefsState,
        onApply: @escaping (EnViPrefsState) -> Void,
        onSaveTypingReport: @escaping () -> Void = {},
        onConvertClipboard: @escaping (UInt8) -> Bool = { _ in false },
        onCheckUpdates: @escaping () -> Void = {},
        onWindowClose: @escaping () -> Void = {}
    ) {
        model = SettingsModel(state: state)
        self.onWindowClose = onWindowClose
        let host = NSHostingController(rootView: SettingsRoot(model: model))
        host.sizingOptions = []
        if #available(macOS 14.0, *) { host.sceneBridgingOptions = [.title, .toolbars] }
        let window = EnViSettingsWindow(
            contentRect: NSRect(x: 0, y: 0, width: 776, height: 520),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered, defer: false
        )
        window.contentViewController = host
        window.title = "EnVi"
        window.toolbarStyle = .unified
        window.setContentSize(NSSize(width: 776, height: 520))
        window.contentMinSize = NSSize(width: 660, height: 440)
        window.center()
        super.init(window: window)
        window.delegate = self
        window.onSelectPage = { [weak self] in self?.model.page = SettingsPage.allCases[$0] }
        model.onApply = onApply
        model.onSaveTypingReport = onSaveTypingReport
        model.onConvertClipboard = onConvertClipboard
        model.onCheckUpdates = onCheckUpdates
        EnViL10n.applyAppearance(state.appearanceMode)
        watchPermission()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    deinit { statusTimer?.invalidate() }

    func windowWillClose(_ notification: Notification) {
        statusTimer?.invalidate()
        statusTimer = nil
        onWindowClose()
    }

    func syncLiveState(enabled: Bool, method: UInt8) { model.sync(enabled: enabled, method: method) }

    func setUpdateStatus(_ text: String, isBusy: Bool, color: NSColor) {
        model.updateText = text
        model.isUpdating = isBusy
        model.updateColor = Color(nsColor: color)
    }

    /// Chỉ hỏi lại khi chưa có quyền; có rồi thì thôi để không tốn pin.
    private func watchPermission() {
        guard !model.isTrusted else { return }
        let timer = Timer.scheduledTimer(withTimeInterval: 1.5, repeats: true) { [weak self] timer in
            guard AXIsProcessTrusted() else { return }
            self?.model.isTrusted = true
            timer.invalidate()
        }
        timer.tolerance = 0.5
        statusTimer = timer
    }
}
