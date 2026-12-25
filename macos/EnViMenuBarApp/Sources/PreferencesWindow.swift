// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import ApplicationServices
import Cocoa
import UniformTypeIdentifiers

struct EnViPrefsState {
    var enabled: Bool
    var launchAtLogin: Bool
    var method: UInt8
    var modernTone: Bool
    var smartRestore: Bool
    var autoCorrect: Bool
    var autoCapitalize: Bool
    var quickTyping: Bool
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

/// Zero-dependency bilingual (Vietnamese / English) helper following macOS locale by default.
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

/// Custom NSWindow enabling standard macOS shortcuts (⌘1-⌘4 switch tabs, ⌘W / Esc close).
private final class EnViSettingsWindow: NSWindow {
    var onSelectTab: ((Int) -> Void)?

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        let flags = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        if flags == .command, let ch = event.charactersIgnoringModifiers?.lowercased() {
            switch ch {
            case "1": onSelectTab?(0); return true
            case "2": onSelectTab?(1); return true
            case "3": onSelectTab?(2); return true
            case "4": onSelectTab?(3); return true
            case "5": onSelectTab?(4); return true
            case "w": close(); return true
            default: break
            }
        }
        if event.keyCode == 53 { // Esc
            close()
            return true
        }
        return super.performKeyEquivalent(with: event)
    }
}

/// EnVi Settings window (Bilingual VI/EN + Light/Dark/System).
final class EnViPreferencesWindowController: NSWindowController, NSWindowDelegate, NSTableViewDataSource, NSTableViewDelegate {
    private var state: EnViPrefsState
    private var onApply: ((EnViPrefsState) -> Void)?
    private var onExportDiag: (() -> Void)?
    private var onConvertClipboard: ((UInt8) -> Bool)?
    private var onCheckUpdates: (() -> Void)?
    private var onWindowClose: (() -> Void)?

    private var selectedTabIndex: Int = 0
    private var sidebarRows: [AppleSidebarRow] = []
    private var detailContainer: NSView?
    private var tabViews: [NSView] = []

    private var enabledSwitch: NSSwitch?
    private var methodSegment: NSSegmentedControl?
    private var hotkeyPopUp: NSPopUpButton?
    private var modernToneSwitch: NSSwitch?
    private var smartRestoreSwitch: NSSwitch?
    private var autoCorrectSwitch: NSSwitch?
    private var autoCapitalizeSwitch: NSSwitch?
    private var quickTypingSwitch: NSSwitch?
    private var macroInEnglishSwitch: NSSwitch?
    private var toggleSoundSwitch: NSSwitch?
    private var onSaveTypingReport: (() -> Void)?
    private var wStandaloneSwitch: NSSwitch?
    private var quitRivalsSwitch: NSSwitch?
    private var macroEnabledSwitch: NSSwitch?
    private var launchAtLoginSwitch: NSSwitch?
    private var badgeStylePopUp: NSPopUpButton?
    private var remoteModePopUp: NSPopUpButton?
    private var autoUpdateSwitch: NSSwitch?
    private var checkUpdateButton: NSButton?
    private var languagePopUp: NSPopUpButton?
    private var appearanceSegment: NSSegmentedControl?

    private var macroKeyField: NSTextField?
    private var macroValField: NSTextField?
    private var macroList: CardListView?
    private var sortedMacroKeys: [String] = []

    private var runningAppsPopUp: NSPopUpButton?
    private var runningBundleIds: [String] = []
    private var bypassList: CardListView?
    private var toastLabel: NSTextField?
    private var statusIconView: NSImageView?
    private var statusLabel: NSTextField?
    private var statusTimer: Timer?
    private var lastTrustedState: Bool?

    private func L(_ vi: String, _ en: String) -> String {
        EnViL10n.t(state.uiLanguage, vi: vi, en: en)
    }

    init(
        state: EnViPrefsState,
        onApply: @escaping (EnViPrefsState) -> Void,
        onExportDiag: @escaping () -> Void = {},
        onSaveTypingReport: @escaping () -> Void = {},
        onConvertClipboard: @escaping (UInt8) -> Bool = { _ in false },
        onCheckUpdates: @escaping () -> Void = {},
        onWindowClose: @escaping () -> Void = {}
    ) {
        self.state = state
        self.onApply = onApply
        self.onExportDiag = onExportDiag
        self.onSaveTypingReport = onSaveTypingReport
        self.onConvertClipboard = onConvertClipboard
        self.onCheckUpdates = onCheckUpdates
        self.onWindowClose = onWindowClose
        self.sortedMacroKeys = state.macros.keys.sorted()

        let win = EnViSettingsWindow(
            contentRect: NSRect(x: 0, y: 0, width: 820, height: 580),
            styleMask: [.titled, .closable, .miniaturizable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        win.title = EnViL10n.t(state.uiLanguage, vi: "Cài đặt EnVi", en: "EnVi Settings")
        win.titlebarAppearsTransparent = true
        win.titleVisibility = .hidden
        win.isMovableByWindowBackground = true
        win.backgroundColor = .windowBackgroundColor
        win.center()
        super.init(window: win)
        win.onSelectTab = { [weak self] idx in self?.selectTab(idx) }
        win.delegate = self
        EnViL10n.applyAppearance(state.appearanceMode)
        buildWindow()
        startStatusPolling()
    }

    func windowWillClose(_ notification: Notification) {
        statusTimer?.invalidate()
        statusTimer = nil
        onWindowClose?()
    }

    deinit {
        statusTimer?.invalidate()
    }

    /// Syncs external state changes (e.g. toggling V/E via hotkey) when reopening the cached window.
    func syncLiveState(enabled: Bool, method: UInt8) {
        state.enabled = enabled
        state.method = method
        enabledSwitch?.state = enabled ? .on : .off
        methodSegment?.selectedSegment = Int(min(method, 2))
    }

    /// Displays inline update status without jarring off-center modal alerts.
    func setUpdateStatus(_ text: String, isBusy: Bool, color: NSColor) {
        checkUpdateButton?.isEnabled = !isBusy
        toastLabel?.textColor = color
        toastLabel?.stringValue = text
    }

    private func startStatusPolling() {
        statusTimer?.invalidate()
        statusTimer = nil
        if AXIsProcessTrusted() {
            return
        }
        let t = Timer.scheduledTimer(withTimeInterval: 1.5, repeats: true) { [weak self] timer in
            guard let self = self else { timer.invalidate(); return }
            self.refreshAccessibilityStatus()
            if AXIsProcessTrusted() {
                timer.invalidate()
                self.statusTimer = nil
            }
        }
        t.tolerance = 0.5
        statusTimer = t
    }

    private func refreshAccessibilityStatus(force: Bool = false) {
        let trusted = AXIsProcessTrusted()
        if !force, lastTrustedState == trusted {
            return
        }
        lastTrustedState = trusted
        statusLabel?.stringValue = trusted
            ? L("Đang hoạt động", "Active")
            : L("Chờ cấp quyền", "Needs Access")
        statusLabel?.textColor = trusted ? .secondaryLabelColor : .systemOrange
        let symName = trusted ? "checkmark.circle.fill" : "exclamationmark.triangle.fill"
        if let sym = NSImage(systemSymbolName: symName, accessibilityDescription: nil) {
            let cfg = NSImage.SymbolConfiguration(pointSize: 10.5, weight: .semibold)
            statusIconView?.image = sym.withSymbolConfiguration(cfg)
            statusIconView?.contentTintColor = trusted ? .systemGreen : .systemOrange
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    private func rebuildEntireUI() {
        guard let content = window?.contentView else { return }
        content.subviews.forEach { $0.removeFromSuperview() }
        sidebarRows.removeAll()
        tabViews.removeAll()
        window?.title = L("Cài đặt EnVi", "EnVi Settings")
        buildWindow()
    }

    private func buildWindow() {
        guard let content = window?.contentView else { return }

        let detail = BackdropView(.windowBackground)
        content.addSubview(detail)
        self.detailContainer = detail

        NSLayoutConstraint.activate([
            detail.topAnchor.constraint(equalTo: content.topAnchor),
            detail.bottomAnchor.constraint(equalTo: content.bottomAnchor),
            detail.leadingAnchor.constraint(equalTo: content.leadingAnchor),
            detail.trailingAnchor.constraint(equalTo: content.trailingAnchor),
        ])

        let panel = SidebarPanel()
        detail.addSubview(panel)
        let sidebar = buildSidebar()
        panel.addSubview(sidebar)
        NSLayoutConstraint.activate([
            panel.topAnchor.constraint(equalTo: detail.topAnchor, constant: 8),
            panel.bottomAnchor.constraint(equalTo: detail.bottomAnchor, constant: -8),
            panel.leadingAnchor.constraint(equalTo: detail.leadingAnchor, constant: 8),
            panel.widthAnchor.constraint(equalToConstant: 196),
            sidebar.topAnchor.constraint(equalTo: panel.topAnchor, constant: 42),
            sidebar.bottomAnchor.constraint(equalTo: panel.bottomAnchor, constant: -12),
            sidebar.leadingAnchor.constraint(equalTo: panel.leadingAnchor, constant: 10),
            sidebar.trailingAnchor.constraint(equalTo: panel.trailingAnchor, constant: -10),
        ])

        tabViews = [
            makeScrollPage(L("Gõ phím", "Typing"), buildGeneralPage()),
            makeScrollPage(L("Gõ tắt", "Shortcuts"), buildMacrosPage()),
            makeScrollPage(L("Ứng dụng", "Apps"), buildAppsPage()),
            makeScrollPage(L("Hệ thống", "System"), buildSystemPage()),
            makeScrollPage(L("Thông tin", "About"), buildAboutPage()),
        ]
        for v in tabViews {
            v.wantsLayer = true
            v.isHidden = true
            detail.addSubview(v)
            NSLayoutConstraint.activate([
                v.topAnchor.constraint(equalTo: detail.topAnchor, constant: 18),
                v.bottomAnchor.constraint(equalTo: detail.bottomAnchor),
                v.leadingAnchor.constraint(equalTo: panel.trailingAnchor),
                v.trailingAnchor.constraint(equalTo: detail.trailingAnchor),
            ])
        }
        selectTab(selectedTabIndex)
    }

    /// Mỗi trang cuộn được: trước đây trang cơ bản dài hơn cửa sổ nên bị cắt mất các dòng cuối.
    private func makeScrollPage(_ title: String, _ body: NSView) -> NSView {
        let heading = NSTextField(labelWithString: title)
        heading.font = NSFont.systemFont(ofSize: 22, weight: .bold)
        let stack = NSStackView(views: [heading, body])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 14
        stack.translatesAutoresizingMaskIntoConstraints = false

        let doc = FlippedView()
        doc.translatesAutoresizingMaskIntoConstraints = false
        doc.addSubview(stack)

        let scroll = NSScrollView()
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = true
        scroll.autohidesScrollers = true
        scroll.scrollerStyle = .overlay
        scroll.documentView = doc
        scroll.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            doc.topAnchor.constraint(equalTo: scroll.contentView.topAnchor),
            doc.leadingAnchor.constraint(equalTo: scroll.contentView.leadingAnchor),
            doc.widthAnchor.constraint(equalTo: scroll.contentView.widthAnchor),
            stack.topAnchor.constraint(equalTo: doc.topAnchor, constant: 8),
            stack.bottomAnchor.constraint(equalTo: doc.bottomAnchor, constant: -18),
            stack.leadingAnchor.constraint(equalTo: doc.leadingAnchor, constant: 24),
            // Tính theo khung ngoài, không theo vùng cuộn: chuột rời làm thanh cuộn chiếm chỗ, thẻ hẹp đi.
            stack.widthAnchor.constraint(equalTo: scroll.widthAnchor, constant: -48),
            body.widthAnchor.constraint(equalTo: stack.widthAnchor),
        ])
        return scroll
    }

    private func buildSidebar() -> NSView {
        let column = NSStackView()
        column.orientation = .vertical
        column.alignment = .leading
        column.spacing = 2
        column.translatesAutoresizingMaskIntoConstraints = false

        let iconView = NSImageView()
        iconView.image = NSApp.applicationIconImage
        iconView.translatesAutoresizingMaskIntoConstraints = false
        iconView.widthAnchor.constraint(equalToConstant: 34).isActive = true
        iconView.heightAnchor.constraint(equalToConstant: 34).isActive = true

        let nameLbl = NSTextField(labelWithString: "EnVi")
        nameLbl.font = NSFont.systemFont(ofSize: 16, weight: .bold)
        let sIcon = NSImageView()
        let sLbl = NSTextField(labelWithString: "")
        sLbl.font = NSFont.systemFont(ofSize: 10.5, weight: .medium)
        self.statusIconView = sIcon
        self.statusLabel = sLbl
        let statusRow = NSStackView(views: [sIcon, sLbl])
        statusRow.spacing = 4
        let brandText = NSStackView(views: [nameLbl, statusRow])
        brandText.orientation = .vertical
        brandText.alignment = .leading
        brandText.spacing = 1
        let brand = NSStackView(views: [iconView, brandText])
        brand.spacing = 9
        column.addArrangedSubview(brand)
        column.setCustomSpacing(18, after: brand)
        refreshAccessibilityStatus(force: true)

        let navSpecs: [(String, String, NSColor)] = [
            (L("Gõ phím", "Typing"), "keyboard.fill", .systemBlue),
            (L("Gõ tắt", "Shortcuts"), "text.badge.plus", .systemIndigo),
            (L("Ứng dụng", "Apps"), "app.badge.checkmark.fill", .systemGreen),
            (L("Hệ thống", "System"), "gearshape.fill", .systemGray),
            (L("Thông tin", "About"), "info.circle.fill", .systemTeal),
        ]
        sidebarRows = navSpecs.enumerated().map { idx, spec in
            let tab = AppleSidebarRow(
                title: spec.0,
                symbol: spec.1,
                badgeColor: spec.2,
                tag: idx,
                target: self,
                action: #selector(sidebarClicked(_:))
            )
            column.addArrangedSubview(tab)
            tab.widthAnchor.constraint(equalTo: column.widthAnchor).isActive = true
            return tab
        }
        column.addArrangedSubview(NSView())
        return column
    }

    private func buildAboutPage() -> NSView {
        let page = makePage()

        let icon = NSImageView()
        icon.image = NSApp.applicationIconImage
        icon.imageScaling = .scaleProportionallyUpOrDown
        let name = NSTextField(labelWithString: "EnVi")
        name.font = .systemFont(ofSize: 26, weight: .bold)
        let ver = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "?"
        let version = NSTextField(labelWithString: L("Phiên bản \(ver)", "Version \(ver)"))
        let privacy = NSTextField(labelWithString: L(
            "Mọi phím gõ chỉ xử lý trên máy này, không gửi đi đâu.", "Keystrokes stay on this Mac and are never sent anywhere."
        ))
        for label in [version, privacy] {
            label.font = .systemFont(ofSize: 12)
            label.textColor = .secondaryLabelColor
        }
        let intro = NSStackView(views: [icon, name, version, privacy])
        intro.orientation = .vertical
        intro.spacing = 4
        intro.setCustomSpacing(8, after: icon)
        intro.setCustomSpacing(10, after: version)
        intro.edgeInsets = NSEdgeInsets(top: 8, left: 0, bottom: 8, right: 0)
        NSLayoutConstraint.activate([
            icon.widthAnchor.constraint(equalToConstant: 96),
            icon.heightAnchor.constraint(equalToConstant: 96),
        ])
        addGroup(page, nil, intro)

        let save = NSButton(title: L("Lưu đoạn vừa gõ", "Save Last Typing"), target: self, action: #selector(saveTypingClicked))
        save.bezelStyle = .rounded
        addGroup(page, nil, makeCard(rows: [makeRow(
            title: L("Gặp lỗi gõ? Bấm Control + Option + L", "Typing glitch? Press Control + Option + L"),
            subtitle: L("Lưu vài trăm phím gần nhất vào tệp trên máy", "Saves recent keys to a file on this Mac"),
            control: save
        )]))
        return page
    }

    @objc private func saveTypingClicked() { onSaveTypingReport?() }

    // MARK: - Authentic Apple System Settings Building Blocks

    private func makeSectionTitle(_ text: String) -> NSView {
        let lbl = NSTextField(labelWithString: text)
        lbl.font = NSFont.systemFont(ofSize: 13, weight: .semibold)
        lbl.textColor = .labelColor
        return lbl
    }

    /// Tên nhóm và thẻ của nó, kèm vài nút nhỏ ở góc phải nếu có.
    private func addGroup(_ page: NSStackView, _ title: String?, _ card: NSView, actions: [NSButton] = []) {
        if let last = page.arrangedSubviews.last { page.setCustomSpacing(20, after: last) }
        if let title {
            let header = NSStackView(views: [makeSectionTitle(title), NSView()] + actions)
            header.spacing = 6
            page.addArrangedSubview(header)
            header.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true
            page.setCustomSpacing(8, after: header)
        }
        page.addArrangedSubview(card)
        card.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true
    }

    private func makePage() -> NSStackView {
        let page = NSStackView()
        page.orientation = .vertical
        page.alignment = .leading
        page.spacing = 0
        return page
    }

    private func makeSmallButton(_ title: String, _ action: Selector) -> NSButton {
        let button = NSButton(title: title, target: self, action: action)
        button.bezelStyle = .rounded
        button.controlSize = .small
        return button
    }

    private func makeSwitch(_ on: Bool) -> NSSwitch {
        let sw = NSSwitch()
        sw.controlSize = .small
        sw.state = on ? .on : .off
        sw.target = self
        sw.action = #selector(generalChanged)
        return sw
    }

    private func makeCard(rows: [NSView]) -> NSView {
        let card = EnViGroupedCardView()
        card.translatesAutoresizingMaskIntoConstraints = false
        card.setContentHuggingPriority(.required, for: .vertical)
        card.setContentCompressionResistancePriority(.required, for: .vertical)

        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 0
        stack.translatesAutoresizingMaskIntoConstraints = false
        card.addSubview(stack)

        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: card.topAnchor, constant: 2),
            stack.bottomAnchor.constraint(equalTo: card.bottomAnchor, constant: -2),
            stack.leadingAnchor.constraint(equalTo: card.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: card.trailingAnchor),
        ])

        for (i, row) in rows.enumerated() {
            stack.addArrangedSubview(row)
            row.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
            if i < rows.count - 1 {
                let divWrap = NSView()
                divWrap.translatesAutoresizingMaskIntoConstraints = false
                let div = HairlineDivider()
                divWrap.addSubview(div)
                NSLayoutConstraint.activate([
                    div.topAnchor.constraint(equalTo: divWrap.topAnchor),
                    div.bottomAnchor.constraint(equalTo: divWrap.bottomAnchor),
                    div.leadingAnchor.constraint(equalTo: divWrap.leadingAnchor, constant: 14),
                    div.trailingAnchor.constraint(equalTo: divWrap.trailingAnchor, constant: -14),
                ])
                stack.addArrangedSubview(divWrap)
                divWrap.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
            }
        }
        return card
    }

    private func makeRow(
        title: String,
        subtitle: String? = nil,
        control: NSView
    ) -> NSView {
        let container = AppleInteractiveRowView()
        container.translatesAutoresizingMaskIntoConstraints = false
        let fixedH: CGFloat = subtitle == nil ? 42 : 52
        container.heightAnchor.constraint(equalToConstant: fixedH).isActive = true
        container.setContentHuggingPriority(.required, for: .vertical)

        let textStack = NSStackView()
        textStack.orientation = .vertical
        textStack.alignment = .leading
        textStack.spacing = 2
        textStack.translatesAutoresizingMaskIntoConstraints = false

        let t = NSTextField(labelWithString: title)
        t.font = NSFont.systemFont(ofSize: 13)
        t.textColor = .labelColor
        textStack.addArrangedSubview(t)

        if let sub = subtitle {
            let s = NSTextField(labelWithString: sub)
            s.font = NSFont.systemFont(ofSize: 11)
            s.textColor = .secondaryLabelColor
            textStack.addArrangedSubview(s)
        }

        control.setAccessibilityLabel(title)
        control.translatesAutoresizingMaskIntoConstraints = false
        container.addSubview(textStack)
        container.addSubview(control)

        NSLayoutConstraint.activate([
            textStack.leadingAnchor.constraint(equalTo: container.leadingAnchor, constant: 14),
            textStack.centerYAnchor.constraint(equalTo: container.centerYAnchor),
            textStack.trailingAnchor.constraint(lessThanOrEqualTo: control.leadingAnchor, constant: -14),
            control.trailingAnchor.constraint(equalTo: container.trailingAnchor, constant: -14),
            control.centerYAnchor.constraint(equalTo: container.centerYAnchor),
        ])
        return container
    }

    /// Hàng chỉ có ô nhập và nút, trải hết bề ngang thẻ.
    private func makeBarRow(_ content: NSView) -> NSView {
        let row = NSView()
        row.translatesAutoresizingMaskIntoConstraints = false
        content.translatesAutoresizingMaskIntoConstraints = false
        row.addSubview(content)
        NSLayoutConstraint.activate([
            row.heightAnchor.constraint(equalToConstant: 46),
            content.leadingAnchor.constraint(equalTo: row.leadingAnchor, constant: 14),
            content.trailingAnchor.constraint(equalTo: row.trailingAnchor, constant: -14),
            content.centerYAnchor.constraint(equalTo: row.centerYAnchor),
        ])
        return row
    }

    /// Hàng đầu trang: ô biểu tượng lớn, tên đậm, công tắc cỡ thường.
    private func makeHeroRow(title: String, subtitle: String, symbol: String, color: NSColor, control: NSView) -> NSView {
        let row = NSView()
        let tile = IconTile(symbol: symbol, color: color, title: title, size: 40)
        let name = NSTextField(labelWithString: title)
        name.font = .systemFont(ofSize: 15, weight: .semibold)
        let note = NSTextField(labelWithString: subtitle)
        note.font = .systemFont(ofSize: 12)
        note.textColor = .secondaryLabelColor
        let text = NSStackView(views: [name, note])
        text.orientation = .vertical
        text.alignment = .leading
        text.spacing = 2
        control.setAccessibilityLabel(title)
        for view in [row, text, control] { view.translatesAutoresizingMaskIntoConstraints = false }
        [tile, text, control].forEach(row.addSubview)
        NSLayoutConstraint.activate([
            row.heightAnchor.constraint(equalToConstant: 68),
            tile.leadingAnchor.constraint(equalTo: row.leadingAnchor, constant: 14),
            tile.centerYAnchor.constraint(equalTo: row.centerYAnchor),
            text.leadingAnchor.constraint(equalTo: tile.trailingAnchor, constant: 12),
            text.centerYAnchor.constraint(equalTo: row.centerYAnchor),
            control.trailingAnchor.constraint(equalTo: row.trailingAnchor, constant: -14),
            control.centerYAnchor.constraint(equalTo: row.centerYAnchor),
        ])
        return row
    }

    // MARK: - Pages

    private func buildGeneralPage() -> NSView {
        let page = makePage()

        let enSw = makeSwitch(state.enabled)
        enSw.controlSize = .regular
        self.enabledSwitch = enSw

        let seg = NSSegmentedControl(labels: ["Telex", "VNI", "VIQR"], trackingMode: .selectOne, target: self, action: #selector(generalChanged))
        seg.segmentStyle = .rounded
        seg.selectedSegment = Int(min(state.method, 2))
        seg.widthAnchor.constraint(equalToConstant: 186).isActive = true
        self.methodSegment = seg

        let hkPop = NSPopUpButton(frame: .zero, pullsDown: false)
        let hotkeys = ["ctrl+shift", "opt+z", "ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
        hkPop.addItems(withTitles: [
            L("Control + Shift (Mặc định)", "Control + Shift (Default)"),
            "Option + Z",
            "Control + Option + E",
            "Control + Shift + E",
            "Command + Shift + E",
        ])
        if let idx = hotkeys.firstIndex(of: state.toggleHotkey) { hkPop.selectItem(at: idx) }
        hkPop.target = self; hkPop.action = #selector(generalChanged)
        hkPop.setContentHuggingPriority(.required, for: .horizontal)
        hkPop.setContentCompressionResistancePriority(.required, for: .horizontal)
        hkPop.sizeToFit()
        self.hotkeyPopUp = hkPop
        let soundSw = makeSwitch(state.toggleSound)
        self.toggleSoundSwitch = soundSw

        let card1 = makeCard(rows: [
            makeRow(
                title: L("Kiểu gõ", "Input Method"),
                subtitle: L("Telex: aa → â, s → sắc · VNI: a6 → â, 1 → sắc", "Telex: aa → â, s → acute · VNI: a6 → â, 1 → acute"),
                control: seg
            ),
            makeRow(
                title: L("Phím chuyển Việt – Anh", "Switch Vietnamese / English"),
                subtitle: L("Bấm rồi nhả cùng lúc, hoặc bấm chữ V / E trên thanh menu", "Press and release together, or click V / E in the menu bar"),
                control: hkPop
            ),
            makeRow(
                title: L("Âm báo khi chuyển", "Sound When Switching"),
                subtitle: L("Lỡ chạm phím chuyển là biết ngay", "Notice accidental switches right away"),
                control: soundSw
            ),
        ])
        addGroup(page, nil, makeCard(rows: [makeHeroRow(
            title: L("Gõ tiếng Việt", "Vietnamese Typing"),
            subtitle: L("Nhớ riêng cho từng ứng dụng", "Remembered for each app"),
            symbol: "keyboard.fill", color: .systemBlue, control: enSw
        )]))
        addGroup(page, L("Cơ bản", "Basics"), card1)

        let toneSw = makeSwitch(state.modernTone)
        self.modernToneSwitch = toneSw
        let srSw = makeSwitch(state.smartRestore)
        self.smartRestoreSwitch = srSw
        let acSw = makeSwitch(state.autoCorrect)
        self.autoCorrectSwitch = acSw
        let capSw = makeSwitch(state.autoCapitalize)
        self.autoCapitalizeSwitch = capSw
        let quickSw = makeSwitch(state.quickTyping)
        self.quickTypingSwitch = quickSw
        let wSw = makeSwitch(state.wStandaloneUHorn)
        self.wStandaloneSwitch = wSw
        let rivalSw = makeSwitch(state.quitRivals)
        self.quitRivalsSwitch = rivalSw

        let rmPop = NSPopUpButton(frame: .zero, pullsDown: false)
        rmPop.addItems(withTitles: [
            L("Tự nhường máy từ xa", "Yield to remote IME"),
            L("Gõ trực tiếp từ máy này", "Type directly from here"),
        ])
        rmPop.selectItem(at: Int(min(state.remoteMode, 1)))
        rmPop.target = self; rmPop.action = #selector(generalChanged)
        rmPop.setContentHuggingPriority(.required, for: .horizontal)
        rmPop.setContentCompressionResistancePriority(.required, for: .horizontal)
        rmPop.sizeToFit()
        self.remoteModePopUp = rmPop

        let card2 = makeCard(rows: [
            makeRow(
                title: L("Đặt dấu kiểu mới (hoà, thuý)", "Modern Tone Marks (hoà, thuý)"),
                subtitle: L("Tắt thì gõ ra hòa, thúy", "Turn off for hòa, thúy"),
                control: toneSw
            ),
            makeRow(
                title: L("Giữ nguyên từ tiếng Anh", "Keep English Words"),
                subtitle: L("Không đặt dấu vào từ tiếng Anh và địa chỉ web", "No tone marks on English words and web addresses"),
                control: srSw
            ),
            makeRow(
                title: L("Tự sửa lỗi gõ nhầm", "Fix Typos"),
                subtitle: L("Sửa khi gõ đảo phím, nhầm g và gh", "Fixes swapped keys and g / gh mix-ups"),
                control: acSw
            ),
        ])
        let advancedCard = makeCard(rows: [
            makeRow(
                title: L("Viết hoa đầu câu", "Capitalize sentences"),
                subtitle: L("Sau . ! ? và dấu cách, hoặc sau Enter", "After . ! ? plus space, or after Enter"),
                control: capSw
            ),
            makeRow(
                title: L("Gõ nhanh phụ âm", "Quick consonants"),
                subtitle: L("cc → ch, nn → ng, f → ph, j → gi; cuối từ g → ng, h → nh", "cc → ch, nn → ng, f → ph, j → gi; final g → ng, h → nh"),
                control: quickSw
            ),
            makeRow(
                title: L("Gõ W đứng riêng ra chữ ư", "Standalone W → ư (Telex)"),
                subtitle: L("Bật: gõ w hoặc tw ra ư/tư · Tắt: chỉ dùng uw", "On: w / tw → ư / tư · Off: require uw"),
                control: wSw
            ),
            makeRow(
                title: L("Tự tắt bộ gõ khác", "Quit Other Vietnamese Keyboards"),
                subtitle: L("Hai bộ gõ chạy cùng lúc sẽ lặp chữ, sai dấu", "Two at once cause doubled letters and wrong tones"),
                control: rivalSw
            ),
            makeRow(
                title: L("Điều khiển từ xa", "Remote Desktop"),
                subtitle: L("Chọn gõ trực tiếp nếu máy từ xa chưa cài bộ gõ Việt", "Choose direct typing if the remote PC has no VN IME"),
                control: rmPop
            ),
        ])
        addGroup(page, L("Đặt dấu và chính tả", "Tones and spelling"), card2)
        addGroup(page, L("Nâng cao", "Advanced"), advancedCard)
        return page
    }

    private func buildMacrosPage() -> NSView {
        let page = makePage()

        let mSw = makeSwitch(state.macroEnabled)
        self.macroEnabledSwitch = mSw
        let engSw = makeSwitch(state.macroInEnglish)
        self.macroInEnglishSwitch = engSw

        let kField = NSTextField(string: "")
        kField.placeholderString = L("Từ tắt (vd: vn)", "Shortcut (vn)")
        kField.bezelStyle = .roundedBezel
        kField.widthAnchor.constraint(equalToConstant: 112).isActive = true

        let vField = NSTextField(string: "")
        vField.placeholderString = L("Nội dung thay thế (vd: Việt Nam)", "Replacement (e.g. Việt Nam)")
        vField.bezelStyle = .roundedBezel

        let addBtn = NSButton(title: L("Thêm", "Add"), target: self, action: #selector(addMacroClicked))
        addBtn.bezelStyle = .rounded
        addBtn.bezelColor = .controlAccentColor
        addBtn.keyEquivalent = "\r"
        self.macroKeyField = kField; self.macroValField = vField

        let addStack = NSStackView(views: [kField, vField, addBtn])
        addStack.spacing = 8
        let addRow = makeBarRow(addStack)

        addGroup(page, nil, makeCard(rows: [
            makeRow(
                title: L("Bật gõ tắt", "Text Shortcuts"),
                subtitle: L("Gõ từ tắt rồi bấm phím cách", "Type a shortcut, then press Space"),
                control: mSw
            ),
            makeRow(
                title: L("Dùng cả khi gõ tiếng Anh", "Also in English Mode"),
                subtitle: L("Chỉ thay từ tắt, không đặt dấu", "Expands shortcuts without adding tones"),
                control: engSw
            ),
        ]))
        let list = CardListView(
            emptyText: L("Chưa có từ gõ tắt. Nhập từ tắt và nội dung ở dưới rồi bấm Thêm.", "No shortcuts yet. Fill in the fields below, then click Add."),
            rowHeight: 40, owner: self
        )
        macroList = list
        list.reload()
        addGroup(page, L("Từ gõ tắt", "Saved Shortcuts"), makeCard(rows: [list, addRow]), actions: [
            makeSmallButton(L("Nhập…", "Import…"), #selector(importMacros)),
            makeSmallButton(L("Xuất…", "Export…"), #selector(exportMacros)),
        ])
        return page
    }

    private func buildAppsPage() -> NSView {
        let page = makePage()

        let appPop = NSPopUpButton(frame: .zero, pullsDown: false)
        let apps = NSWorkspace.shared.runningApplications
            .filter { $0.activationPolicy == .regular && $0.bundleIdentifier != nil }
            .sorted { ($0.localizedName ?? "") < ($1.localizedName ?? "") }
        runningBundleIds = apps.compactMap { $0.bundleIdentifier }
        for a in apps {
            appPop.addItem(withTitle: a.localizedName ?? (a.bundleIdentifier ?? ""))
        }
        self.runningAppsPopUp = appPop

        for (item, app) in zip(appPop.itemArray, apps) {
            let icon = app.icon?.copy() as? NSImage
            icon?.size = NSSize(width: 16, height: 16)
            item.image = icon
        }
        let addBtn = NSButton(title: L("Thêm", "Add"), target: self, action: #selector(addBypassApp))
        addBtn.bezelStyle = .rounded
        appPop.setContentHuggingPriority(.defaultLow, for: .horizontal)
        let pick = NSStackView(views: [appPop, addBtn])
        pick.distribution = .fill
        addBtn.setContentHuggingPriority(.required, for: .horizontal)
        pick.spacing = 8
        let list = CardListView(
            emptyText: L("Chưa chọn ứng dụng nào. Ô mật khẩu luôn được tự bỏ qua.", "No apps yet. Password fields are always skipped."),
            rowHeight: 44, owner: self
        )
        bypassList = list
        list.reload()
        addGroup(page, L("Luôn gõ tiếng Anh trong", "Always type English in"), makeCard(rows: [list, makeBarRow(pick)]))
        return page
    }

    private func buildSystemPage() -> NSView {
        let page = makePage()

        // Card 1: Appearance & Language (defaults to System)
        let appSeg = NSSegmentedControl(
            labels: [L("Hệ thống", "System"), L("Sáng", "Light"), L("Tối", "Dark")],
            trackingMode: .selectOne,
            target: self,
            action: #selector(appearanceChanged)
        )
        appSeg.segmentStyle = .rounded
        appSeg.selectedSegment = Int(min(state.appearanceMode, 2))
        appSeg.widthAnchor.constraint(equalToConstant: 186).isActive = true
        self.appearanceSegment = appSeg

        let langPop = NSPopUpButton(frame: .zero, pullsDown: false)
        langPop.addItems(withTitles: [
            L("Hệ thống", "System"),
            "Tiếng Việt",
            "English",
        ])
        switch state.uiLanguage {
        case "vi": langPop.selectItem(at: 1)
        case "en": langPop.selectItem(at: 2)
        default: langPop.selectItem(at: 0)
        }
        langPop.target = self; langPop.action = #selector(languageChanged)
        langPop.setContentHuggingPriority(.required, for: .horizontal)
        langPop.setContentCompressionResistancePriority(.required, for: .horizontal)
        langPop.sizeToFit()
        self.languagePopUp = langPop

        let appearanceCard = makeCard(rows: [
            makeRow(
                title: L("Giao diện", "Appearance"),
                subtitle: L("Mặc định theo macOS", "Follows macOS by default"),
                control: appSeg
            ),
            makeRow(
                title: L("Ngôn ngữ ứng dụng", "App Language"),
                control: langPop
            ),
        ])
        addGroup(page, nil, appearanceCard)

        // Card 2: System integration
        let loginSw = makeSwitch(state.launchAtLogin)
        self.launchAtLoginSwitch = loginSw

        let badgePop = NSPopUpButton(frame: .zero, pullsDown: false)
        badgePop.addItems(withTitles: [
            L("Tối giản (V / E)", "Minimal (V / E)"),
            L("Biểu tượng màu", "Colored Badge"),
        ])
        badgePop.selectItem(at: Int(min(state.badgeStyle, 1)))
        badgePop.target = self; badgePop.action = #selector(generalChanged)
        badgePop.setContentHuggingPriority(.required, for: .horizontal)
        badgePop.setContentCompressionResistancePriority(.required, for: .horizontal)
        badgePop.sizeToFit()
        self.badgeStylePopUp = badgePop

        let axBtn = NSButton(title: L("Mở Cài đặt…", "Open Settings…"), target: self, action: #selector(openAccessibility))
        axBtn.bezelStyle = .rounded

        let autoUpdSw = makeSwitch(true)
        autoUpdSw.isEnabled = false
        self.autoUpdateSwitch = autoUpdSw
        let updBtn = NSButton(title: L("Kiểm tra", "Check Now"), target: self, action: #selector(checkUpdatesClicked))
        updBtn.bezelStyle = .rounded
        updBtn.bezelColor = .controlAccentColor
        self.checkUpdateButton = updBtn
        let updCtrl = NSStackView(views: [updBtn])
        updCtrl.orientation = .horizontal
        updCtrl.spacing = 10

        let sysCard = makeCard(rows: [
            makeRow(title: L("Tự khởi động cùng macOS", "Launch at Login"), control: loginSw),
            makeRow(title: L("Biểu tượng thanh menu", "Menu Bar Icon"), control: badgePop),
            makeRow(title: L("Quyền Trợ năng", "Accessibility Permission"), control: axBtn),
            makeRow(
                title: L("Cập nhật", "Updates"),
                subtitle: L("Tự kiểm tra, luôn hỏi trước khi cài", "Checks automatically, always asks before installing"),
                control: updCtrl
            ),
        ])
        addGroup(page, nil, sysCard)

        // Card 3: Clipboard charset tools
        let b1 = NSButton(title: "Uni → TCVN3", target: self, action: #selector(convUniToTcvn3)); b1.bezelStyle = .rounded
        let b2 = NSButton(title: "TCVN3 → Uni", target: self, action: #selector(convTcvn3ToUni)); b2.bezelStyle = .rounded
        let b3 = NSButton(title: "Uni → VNI", target: self, action: #selector(convUniToVni)); b3.bezelStyle = .rounded
        let convStack = NSStackView(views: [b1, b2, b3])
        convStack.orientation = .horizontal
        convStack.spacing = 6
        let toolCard = makeCard(rows: [
            makeRow(title: L("Chuyển bảng mã chữ đã chép", "Convert Copied Text"), control: convStack),
        ])
        addGroup(page, nil, toolCard)
        page.setCustomSpacing(12, after: toolCard)

        let toast = NSTextField(labelWithString: "")
        toast.font = NSFont.systemFont(ofSize: 12, weight: .medium)
        toast.textColor = .systemGreen
        self.toastLabel = toast
        page.addArrangedSubview(toast)
        return page
    }

    // MARK: - Actions

    private func selectTab(_ index: Int) {
        selectedTabIndex = index
        for (i, row) in sidebarRows.enumerated() {
            row.isSelectedItem = (i == index)
        }
        let reduceMotion = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
        for (i, v) in tabViews.enumerated() {
            if i == index {
                v.isHidden = false
                if reduceMotion {
                    v.alphaValue = 1.0
                } else {
                    v.alphaValue = 0.0
                    NSAnimationContext.runAnimationGroup { ctx in
                        ctx.duration = 0.12
                        ctx.timingFunction = CAMediaTimingFunction(name: .easeOut)
                        v.animator().alphaValue = 1.0
                    }
                }
            } else {
                v.isHidden = true
            }
        }
    }

    @objc private func sidebarClicked(_ sender: AppleSidebarRow) {
        selectTab(sender.indexTag)
    }

    @objc private func appearanceChanged() {
        let mode = UInt8(max(0, min(appearanceSegment?.selectedSegment ?? 0, 2)))
        state.appearanceMode = mode
        EnViL10n.applyAppearance(mode)
        onApply?(state)
    }

    @objc private func languageChanged() {
        let idx = languagePopUp?.indexOfSelectedItem ?? 0
        state.uiLanguage = idx == 1 ? "vi" : (idx == 2 ? "en" : "auto")
        onApply?(state)
        rebuildEntireUI()
    }

    @objc private func generalChanged() {
        let hotkeys = ["ctrl+shift", "opt+z", "ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
        state.enabled = (enabledSwitch?.state == .on)
        state.method = UInt8(max(0, methodSegment?.selectedSegment ?? 0))
        state.modernTone = (modernToneSwitch?.state == .on)
        state.smartRestore = (smartRestoreSwitch?.state == .on)
        state.autoCorrect = (autoCorrectSwitch?.state == .on)
        state.autoCapitalize = (autoCapitalizeSwitch?.state == .on)
        state.quickTyping = (quickTypingSwitch?.state == .on)
        state.macroInEnglish = (macroInEnglishSwitch?.state == .on)
        state.toggleSound = (toggleSoundSwitch?.state == .on)
        state.wStandaloneUHorn = (wStandaloneSwitch?.state == .on)
        state.quitRivals = (quitRivalsSwitch?.state == .on)
        state.macroEnabled = (macroEnabledSwitch?.state == .on)
        state.launchAtLogin = (launchAtLoginSwitch?.state == .on)
        state.badgeStyle = UInt8(max(0, badgeStylePopUp?.indexOfSelectedItem ?? 0))
        state.remoteMode = UInt8(max(0, remoteModePopUp?.indexOfSelectedItem ?? 0))
        state.autoUpdate = (autoUpdateSwitch?.state == .on)
        let hkIdx = max(0, min(hotkeyPopUp?.indexOfSelectedItem ?? 0, hotkeys.count - 1))
        state.toggleHotkey = hotkeys[hkIdx]
        onApply?(state)
    }

    @objc private func addMacroClicked() {
        let k = (macroKeyField?.stringValue ?? "").trimmingCharacters(in: .whitespaces)
        let v = (macroValField?.stringValue ?? "").trimmingCharacters(in: .whitespaces)
        guard !k.isEmpty, !v.isEmpty else { return }
        state.macros[k] = v
        sortedMacroKeys = state.macros.keys.sorted()
        macroKeyField?.stringValue = ""
        macroValField?.stringValue = ""
        macroList?.reload()
        onApply?(state)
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

    @objc private func importMacros() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = false
        guard panel.runModal() == .OK, let url = panel.url else { return }
        let size = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? nil
        guard let size = size, size <= 1_000_000, let text = try? String(contentsOf: url, encoding: .utf8) else {
            notify(L("Không đọc được tệp (cần tệp chữ UTF-8, dưới 1 MB)", "Could not read the file (UTF-8 text under 1 MB)"))
            return
        }
        let incoming = Self.parseMacros(text)
        notify(incoming.isEmpty
            ? L("Tệp không có dòng nào dạng từ tắt:nội dung", "No shortcut:text lines found")
            : L("Đã nhập \(incoming.count) từ gõ tắt", "Imported \(incoming.count) macros"))
        guard !incoming.isEmpty else { return }
        // Từ trùng lấy theo tệp nhập vào.
        state.macros.merge(incoming) { _, new in new }
        sortedMacroKeys = state.macros.keys.sorted()
        macroList?.reload()
        onApply?(state)
    }

    @objc private func exportMacros() {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = "envi-go-tat.txt"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do {
            try Self.formatMacros(state.macros).write(to: url, atomically: true, encoding: .utf8)
        } catch {
            notify(L("Không ghi được tệp", "Could not write the file"))
        }
    }

    private func removeMacro(_ key: String) {
        state.macros.removeValue(forKey: key)
        sortedMacroKeys = state.macros.keys.sorted()
        macroList?.reload()
        onApply?(state)
    }

    @objc private func addBypassApp() {
        guard let idx = runningAppsPopUp?.indexOfSelectedItem, idx >= 0, idx < runningBundleIds.count else { return }
        let bid = runningBundleIds[idx]
        if !state.bypassApps.contains(bid) {
            state.bypassApps.append(bid)
            bypassList?.reload()
            onApply?(state)
        }
    }

    private func removeBypassApp(_ id: String) {
        state.bypassApps.removeAll { $0 == id }
        bypassList?.reload()
        onApply?(state)
    }

    @objc private func openAccessibility() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
            NSWorkspace.shared.open(url)
        }
    }

    @objc private func checkUpdatesClicked() {
        onCheckUpdates?()
    }

    private func showToast(_ msg: String) {
        toastLabel?.stringValue = msg
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.2) { [weak self] in
            self?.toastLabel?.stringValue = ""
        }
    }

    private func convert(_ mode: UInt8, _ done: String) {
        let ok = onConvertClipboard?(mode) ?? false
        toastLabel?.textColor = ok ? .systemGreen : .systemOrange
        showToast(ok ? done : L("Clipboard không có chữ để chuyển", "Clipboard has no text to convert"))
    }

    private func notify(_ message: String) {
        guard let window = window else { return }
        let alert = NSAlert()
        alert.messageText = message
        alert.beginSheetModal(for: window)
    }

    @objc private func exportDiagClicked() { onExportDiag?(); showToast(L("✓ Đã xuất ~/Desktop/envi-diagnostics.json", "✓ Exported ~/Desktop/envi-diagnostics.json")) }
    @objc private func convUniToTcvn3() { convert(0, L("✓ Đã chuyển Clipboard sang TCVN3", "✓ Converted Clipboard to TCVN3")) }
    @objc private func convTcvn3ToUni() { convert(1, L("✓ Đã chuyển Clipboard sang Unicode", "✓ Converted Clipboard to Unicode")) }
    @objc private func convUniToVni() { convert(2, L("✓ Đã chuyển Clipboard sang VNI Windows", "✓ Converted Clipboard to VNI Windows")) }

    // MARK: - TableView

    func numberOfRows(in tableView: NSTableView) -> Int {
        tableView === bypassList?.table ? state.bypassApps.count : tableView === macroList?.table ? sortedMacroKeys.count : 0
    }

    func tableView(_ tableView: NSTableView, rowViewForRow row: Int) -> NSTableRowView? {
        // Dưới danh sách luôn còn hàng nhập, thẻ đã tự kẻ đường ngăn trước hàng đó.
        let view = CardListRowView()
        view.isLast = row == tableView.numberOfRows - 1
        return view
    }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let removeLabel = L("Xóa", "Remove")
        if tableView === macroList?.table {
            let key = sortedMacroKeys[row]
            return CardListCell(icon: nil, title: key, detail: state.macros[key] ?? "", removeLabel: removeLabel) { [weak self] in
                self?.removeMacro(key)
            }
        }
        let id = state.bypassApps[row]
        // App đã gỡ thì không còn tên và biểu tượng, đành hiện mã.
        let path = NSWorkspace.shared.urlForApplication(withBundleIdentifier: id)?.path
        return CardListCell(
            icon: path.map(NSWorkspace.shared.icon(forFile:)) ?? NSWorkspace.shared.icon(for: .applicationBundle),
            title: path.map(FileManager.default.displayName(atPath:)) ?? id,
            detail: "", removeLabel: removeLabel
        ) { [weak self] in self?.removeBypassApp(id) }
    }

    /// Phím Delete xóa mục đang chọn.
    override func keyDown(with event: NSEvent) {
        guard event.keyCode == 51 || event.keyCode == 117 else { return super.keyDown(with: event) }
        if let row = macroList?.table.selectedRow, row >= 0, window?.firstResponder === macroList?.table {
            removeMacro(sortedMacroKeys[row])
        } else if let row = bypassList?.table.selectedRow, row >= 0, window?.firstResponder === bypassList?.table {
            removeBypassApp(state.bypassApps[row])
        } else {
            super.keyDown(with: event)
        }
    }
}
