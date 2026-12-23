// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import ApplicationServices
import Cocoa

struct EVPrefsState {
    var enabled: Bool
    var launchAtLogin: Bool
    var method: UInt8
    var modernTone: Bool
    var smartRestore: Bool
    var autoCorrect: Bool
    var macroEnabled: Bool
    var badgeStyle: UInt8 // 0 = Minimal V/E glyph, 1 = Colored badge
    var remoteMode: UInt8 // 0 = PassThroughToRemote, 1 = LocalSafeCommit
    var autoUpdate: Bool
    var toggleHotkey: String
    var macros: [String: String]
    var bypassApps: [String]
}

/// Dynamic Apple grouped settings card that automatically adapts to Light & Dark Mode.
private final class AppleGroupedCardView: NSView {
    override var wantsUpdateLayer: Bool { true }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        layer?.cornerRadius = 12
        layer?.masksToBounds = false
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func updateLayer() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let isDark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            layer?.backgroundColor = (isDark
                ? NSColor(calibratedWhite: 1.0, alpha: 0.055)
                : NSColor.controlBackgroundColor
            ).cgColor
            layer?.borderWidth = isDark ? 0.75 : 0.5
            layer?.borderColor = (isDark
                ? NSColor(calibratedWhite: 1.0, alpha: 0.11)
                : NSColor(calibratedWhite: 0.0, alpha: 0.09)
            ).cgColor
        }
    }
}

/// Dynamic 0.5pt Apple inset hairline separator.
private final class HairlineDivider: NSView {
    override var wantsUpdateLayer: Bool { true }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        translatesAutoresizingMaskIntoConstraints = false
        heightAnchor.constraint(equalToConstant: 0.5).isActive = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func updateLayer() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            layer?.backgroundColor = NSColor.separatorColor.withAlphaComponent(0.55).cgColor
        }
    }
}

/// Authentic macOS System Settings sidebar row: 22x22 colored SF Symbol squircle + hover + accent selection.
private final class AppleSidebarRow: NSControl {
    let indexTag: Int
    private let badgeView = NSView()
    private let iconView = NSImageView()
    private let titleLabel = NSTextField(labelWithString: "")
    private var trackingArea: NSTrackingArea?
    private var isHovered = false {
        didSet { needsDisplay = true; updateAppearance() }
    }
    var isSelectedItem = false {
        didSet { needsDisplay = true; updateAppearance() }
    }
    private let badgeColor: NSColor

    init(title: String, symbol: String, badgeColor: NSColor, tag: Int, target: AnyObject?, action: Selector?) {
        self.indexTag = tag
        self.badgeColor = badgeColor
        super.init(frame: .zero)
        self.target = target
        self.action = action
        self.wantsLayer = true
        self.layer?.cornerRadius = 8
        self.translatesAutoresizingMaskIntoConstraints = false
        self.heightAnchor.constraint(equalToConstant: 34).isActive = true

        badgeView.wantsLayer = true
        badgeView.layer?.cornerRadius = 5.5
        badgeView.translatesAutoresizingMaskIntoConstraints = false

        if let sym = NSImage(systemSymbolName: symbol, accessibilityDescription: title) {
            let cfg = NSImage.SymbolConfiguration(pointSize: 11.5, weight: .semibold)
            iconView.image = sym.withSymbolConfiguration(cfg)
        }
        iconView.contentTintColor = .white
        iconView.translatesAutoresizingMaskIntoConstraints = false
        badgeView.addSubview(iconView)

        titleLabel.stringValue = title
        titleLabel.font = NSFont.systemFont(ofSize: 13, weight: .medium)
        titleLabel.lineBreakMode = .byTruncatingTail
        titleLabel.translatesAutoresizingMaskIntoConstraints = false

        addSubview(badgeView)
        addSubview(titleLabel)

        NSLayoutConstraint.activate([
            badgeView.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 8),
            badgeView.centerYAnchor.constraint(equalTo: centerYAnchor),
            badgeView.widthAnchor.constraint(equalToConstant: 22),
            badgeView.heightAnchor.constraint(equalToConstant: 22),

            iconView.centerXAnchor.constraint(equalTo: badgeView.centerXAnchor),
            iconView.centerYAnchor.constraint(equalTo: badgeView.centerYAnchor),

            titleLabel.leadingAnchor.constraint(equalTo: badgeView.trailingAnchor, constant: 9),
            titleLabel.trailingAnchor.constraint(lessThanOrEqualTo: trailingAnchor, constant: -8),
            titleLabel.centerYAnchor.constraint(equalTo: centerYAnchor),
        ])
        updateAppearance()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let ta = trackingArea { removeTrackingArea(ta) }
        let ta = NSTrackingArea(
            rect: bounds,
            options: [.mouseEnteredAndExited, .activeInActiveApp, .inVisibleRect],
            owner: self,
            userInfo: nil
        )
        addTrackingArea(ta)
        trackingArea = ta
    }

    override func mouseEntered(with event: NSEvent) { isHovered = true }
    override func mouseExited(with event: NSEvent) { isHovered = false }
    override func mouseDown(with event: NSEvent) {
        if let act = action {
            NSApp.sendAction(act, to: target, from: self)
        }
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        updateAppearance()
    }

    private func updateAppearance() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            if isSelectedItem {
                layer?.backgroundColor = NSColor.controlAccentColor.cgColor
                badgeView.layer?.backgroundColor = NSColor.white.withAlphaComponent(0.22).cgColor
                iconView.contentTintColor = .white
                titleLabel.textColor = .white
                titleLabel.font = NSFont.systemFont(ofSize: 13, weight: .semibold)
            } else {
                layer?.backgroundColor = isHovered
                    ? NSColor.labelColor.withAlphaComponent(0.06).cgColor
                    : NSColor.clear.cgColor
                badgeView.layer?.backgroundColor = badgeColor.cgColor
                iconView.contentTintColor = .white
                titleLabel.textColor = .labelColor
                titleLabel.font = NSFont.systemFont(ofSize: 13, weight: .regular)
            }
        }
    }
}

/// Authentic macOS Sequoia/Tahoe System Settings window for EV.
final class EVPreferencesWindowController: NSWindowController, NSTableViewDataSource, NSTableViewDelegate {
    private var state: EVPrefsState
    private var onApply: ((EVPrefsState) -> Void)?
    private var onExportDiag: (() -> Void)?
    private var onConvertClipboard: ((UInt8) -> Void)?
    private var onCheckUpdates: (() -> Void)?

    private var sidebarRows: [AppleSidebarRow] = []
    private var detailContainer: NSView?
    private var tabViews: [NSView] = []

    private var enabledSwitch: NSSwitch?
    private var methodSegment: NSSegmentedControl?
    private var hotkeyPopUp: NSPopUpButton?
    private var modernToneSwitch: NSSwitch?
    private var smartRestoreSwitch: NSSwitch?
    private var autoCorrectSwitch: NSSwitch?
    private var macroEnabledSwitch: NSSwitch?
    private var launchAtLoginSwitch: NSSwitch?
    private var badgeStylePopUp: NSPopUpButton?
    private var remoteModePopUp: NSPopUpButton?
    private var autoUpdateSwitch: NSSwitch?

    private var macroKeyField: NSTextField?
    private var macroValField: NSTextField?
    private var macroTable: NSTableView?
    private var macroEmptyLabel: NSTextField?
    private var sortedMacroKeys: [String] = []

    private var runningAppsPopUp: NSPopUpButton?
    private var runningBundleIds: [String] = []
    private var bypassTable: NSTableView?
    private var bypassEmptyLabel: NSTextField?
    private var toastLabel: NSTextField?
    private var statusIconView: NSImageView?
    private var statusLabel: NSTextField?
    private var statusTimer: Timer?

    init(
        state: EVPrefsState,
        onApply: @escaping (EVPrefsState) -> Void,
        onExportDiag: @escaping () -> Void = {},
        onConvertClipboard: @escaping (UInt8) -> Void = { _ in },
        onCheckUpdates: @escaping () -> Void = {}
    ) {
        self.state = state
        self.onApply = onApply
        self.onExportDiag = onExportDiag
        self.onConvertClipboard = onConvertClipboard
        self.onCheckUpdates = onCheckUpdates
        self.sortedMacroKeys = state.macros.keys.sorted()

        let win = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 690, height: 472),
            styleMask: [.titled, .closable, .miniaturizable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        win.title = "Cài đặt EV"
        win.titlebarAppearsTransparent = true
        win.titleVisibility = .hidden
        win.isMovableByWindowBackground = true
        win.backgroundColor = .underPageBackgroundColor
        win.center()
        super.init(window: win)
        buildWindow()
        startStatusPolling()
    }

    deinit {
        statusTimer?.invalidate()
    }

    private func startStatusPolling() {
        statusTimer?.invalidate()
        statusTimer = Timer.scheduledTimer(withTimeInterval: 1.2, repeats: true) { [weak self] _ in
            self?.refreshAccessibilityStatus()
        }
    }

    private func refreshAccessibilityStatus() {
        let trusted = AXIsProcessTrusted()
        statusLabel?.stringValue = trusted ? "Đang hoạt động" : "Chờ cấp quyền"
        statusLabel?.textColor = trusted ? .systemGreen : .systemOrange
        let symName = trusted ? "checkmark.circle.fill" : "exclamationmark.triangle.fill"
        if let sym = NSImage(systemSymbolName: symName, accessibilityDescription: nil) {
            let cfg = NSImage.SymbolConfiguration(pointSize: 10.5, weight: .semibold)
            statusIconView?.image = sym.withSymbolConfiguration(cfg)
            statusIconView?.contentTintColor = trusted ? .systemGreen : .systemOrange
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    private func buildWindow() {
        guard let content = window?.contentView else { return }

        // 1. Left translucent Apple sidebar (macOS System Settings proportions: 192pt)
        let sidebar = NSVisualEffectView()
        sidebar.material = .sidebar
        sidebar.blendingMode = .behindWindow
        sidebar.state = .active
        sidebar.translatesAutoresizingMaskIntoConstraints = false
        content.addSubview(sidebar)

        // Hairline vertical divider
        let vDivider = NSView()
        vDivider.wantsLayer = true
        vDivider.layer?.backgroundColor = NSColor.separatorColor.withAlphaComponent(0.6).cgColor
        vDivider.translatesAutoresizingMaskIntoConstraints = false
        content.addSubview(vDivider)

        // 2. Right calm under-page detail canvas
        let detail = NSView()
        detail.wantsLayer = true
        detail.translatesAutoresizingMaskIntoConstraints = false
        content.addSubview(detail)
        self.detailContainer = detail

        NSLayoutConstraint.activate([
            sidebar.topAnchor.constraint(equalTo: content.topAnchor),
            sidebar.bottomAnchor.constraint(equalTo: content.bottomAnchor),
            sidebar.leadingAnchor.constraint(equalTo: content.leadingAnchor),
            sidebar.widthAnchor.constraint(equalToConstant: 192),

            vDivider.topAnchor.constraint(equalTo: content.topAnchor),
            vDivider.bottomAnchor.constraint(equalTo: content.bottomAnchor),
            vDivider.leadingAnchor.constraint(equalTo: sidebar.trailingAnchor),
            vDivider.widthAnchor.constraint(equalToConstant: 0.5),

            detail.topAnchor.constraint(equalTo: content.topAnchor),
            detail.bottomAnchor.constraint(equalTo: content.bottomAnchor),
            detail.leadingAnchor.constraint(equalTo: vDivider.trailingAnchor),
            detail.trailingAnchor.constraint(equalTo: content.trailingAnchor),
        ])

        buildSidebarContent(in: sidebar)

        tabViews = [
            buildGeneralPage(),
            buildMacrosPage(),
            buildAppsPage(),
            buildSystemPage(),
        ]
        for (idx, v) in tabViews.enumerated() {
            v.translatesAutoresizingMaskIntoConstraints = false
            v.isHidden = true
            detail.addSubview(v)
            var constraints = [
                v.topAnchor.constraint(equalTo: detail.topAnchor, constant: 24),
                v.leadingAnchor.constraint(equalTo: detail.leadingAnchor, constant: 24),
                v.trailingAnchor.constraint(equalTo: detail.trailingAnchor, constant: -24),
            ]
            if idx == 1 || idx == 2 {
                constraints.append(v.bottomAnchor.constraint(equalTo: detail.bottomAnchor, constant: -20))
            }
            NSLayoutConstraint.activate(constraints)
        }
        selectTab(0)
    }

    private func buildSidebarContent(in sidebar: NSView) {
        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 3
        stack.translatesAutoresizingMaskIntoConstraints = false
        sidebar.addSubview(stack)

        // Apple Account-style brand header below traffic lights
        let brandRow = NSStackView()
        brandRow.orientation = .horizontal
        brandRow.alignment = .centerY
        brandRow.spacing = 10
        brandRow.translatesAutoresizingMaskIntoConstraints = false

        let iconView = NSImageView()
        iconView.image = NSApp.applicationIconImage
        iconView.translatesAutoresizingMaskIntoConstraints = false
        iconView.widthAnchor.constraint(equalToConstant: 40).isActive = true
        iconView.heightAnchor.constraint(equalToConstant: 40).isActive = true

        let brandText = NSStackView()
        brandText.orientation = .vertical
        brandText.alignment = .leading
        brandText.spacing = 2

        let nameLbl = NSTextField(labelWithString: "EV")
        nameLbl.font = NSFont.systemFont(ofSize: 16, weight: .bold)

        let statusRow = NSStackView()
        statusRow.orientation = .horizontal
        statusRow.alignment = .centerY
        statusRow.spacing = 4
        let sIcon = NSImageView()
        sIcon.translatesAutoresizingMaskIntoConstraints = false
        let sLbl = NSTextField(labelWithString: "")
        sLbl.font = NSFont.systemFont(ofSize: 11, weight: .medium)
        self.statusIconView = sIcon
        self.statusLabel = sLbl
        statusRow.addArrangedSubview(sIcon)
        statusRow.addArrangedSubview(sLbl)

        brandText.addArrangedSubview(nameLbl)
        brandText.addArrangedSubview(statusRow)
        brandRow.addArrangedSubview(iconView)
        brandRow.addArrangedSubview(brandText)

        stack.addArrangedSubview(brandRow)
        stack.setCustomSpacing(20, after: brandRow)
        refreshAccessibilityStatus()

        let navSpecs: [(String, String, NSColor)] = [
            ("Cơ bản", "keyboard.fill", .systemBlue),
            ("Gõ tắt", "text.badge.plus", .systemIndigo),
            ("Ứng dụng", "app.badge.checkmark.fill", .systemGreen),
            ("Hệ thống", "gearshape.fill", .systemGray),
        ]
        sidebarRows = navSpecs.enumerated().map { idx, spec in
            let row = AppleSidebarRow(
                title: spec.0,
                symbol: spec.1,
                badgeColor: spec.2,
                tag: idx,
                target: self,
                action: #selector(sidebarClicked(_:))
            )
            stack.addArrangedSubview(row)
            row.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
            return row
        }

        let ver = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0.9.7"
        let footerLbl = NSTextField(labelWithString: "EV v\(ver) · 100% Offline")
        footerLbl.font = NSFont.systemFont(ofSize: 10.5, weight: .medium)
        footerLbl.textColor = .tertiaryLabelColor
        footerLbl.translatesAutoresizingMaskIntoConstraints = false
        sidebar.addSubview(footerLbl)

        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: sidebar.topAnchor, constant: 44),
            stack.leadingAnchor.constraint(equalTo: sidebar.leadingAnchor, constant: 12),
            stack.trailingAnchor.constraint(equalTo: sidebar.trailingAnchor, constant: -12),

            footerLbl.bottomAnchor.constraint(equalTo: sidebar.bottomAnchor, constant: -14),
            footerLbl.leadingAnchor.constraint(equalTo: sidebar.leadingAnchor, constant: 16),
        ])
    }

    // MARK: - Authentic Apple System Settings Building Blocks

    private func makePageHeader(title: String, subtitle: String) -> NSView {
        let s = NSStackView()
        s.orientation = .vertical
        s.alignment = .leading
        s.spacing = 3
        let t = NSTextField(labelWithString: title)
        t.font = NSFont.systemFont(ofSize: 20, weight: .bold)
        let sub = NSTextField(labelWithString: subtitle)
        sub.font = NSFont.systemFont(ofSize: 12)
        sub.textColor = .secondaryLabelColor
        s.addArrangedSubview(t)
        s.addArrangedSubview(sub)
        return s
    }

    private func makeSectionTitle(_ text: String) -> NSView {
        let lbl = NSTextField(labelWithString: text)
        lbl.font = NSFont.systemFont(ofSize: 11.5, weight: .semibold)
        lbl.textColor = .secondaryLabelColor
        return lbl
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
        let card = AppleGroupedCardView()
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

    private func makeRow(title: String, subtitle: String? = nil, control: NSView) -> NSView {
        let container = NSView()
        container.translatesAutoresizingMaskIntoConstraints = false
        let fixedH: CGFloat = subtitle == nil ? 40 : 50
        container.heightAnchor.constraint(equalToConstant: fixedH).isActive = true
        container.setContentHuggingPriority(.required, for: .vertical)

        let textStack = NSStackView()
        textStack.orientation = .vertical
        textStack.alignment = .leading
        textStack.spacing = 2
        textStack.translatesAutoresizingMaskIntoConstraints = false

        let t = NSTextField(labelWithString: title)
        t.font = NSFont.systemFont(ofSize: 13, weight: .regular)
        t.textColor = .labelColor
        textStack.addArrangedSubview(t)

        if let sub = subtitle {
            let s = NSTextField(labelWithString: sub)
            s.font = NSFont.systemFont(ofSize: 11)
            s.textColor = .secondaryLabelColor
            textStack.addArrangedSubview(s)
        }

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

    private func wrapTable(_ table: NSTableView, emptyText: String, minHeight: CGFloat) -> (NSView, NSTextField) {
        let holder = AppleGroupedCardView()
        holder.layer?.masksToBounds = true
        holder.translatesAutoresizingMaskIntoConstraints = false
        holder.heightAnchor.constraint(greaterThanOrEqualToConstant: minHeight).isActive = true
        holder.setContentHuggingPriority(.defaultLow, for: .vertical)

        let scroll = NSScrollView()
        scroll.borderType = .noBorder
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = false
        scroll.documentView = table
        scroll.translatesAutoresizingMaskIntoConstraints = false
        holder.addSubview(scroll)

        let emptyLbl = NSTextField(labelWithString: emptyText)
        emptyLbl.font = NSFont.systemFont(ofSize: 12)
        emptyLbl.textColor = .tertiaryLabelColor
        emptyLbl.alignment = .center
        emptyLbl.translatesAutoresizingMaskIntoConstraints = false
        holder.addSubview(emptyLbl)

        NSLayoutConstraint.activate([
            scroll.topAnchor.constraint(equalTo: holder.topAnchor),
            scroll.bottomAnchor.constraint(equalTo: holder.bottomAnchor),
            scroll.leadingAnchor.constraint(equalTo: holder.leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: holder.trailingAnchor),

            emptyLbl.centerXAnchor.constraint(equalTo: holder.centerXAnchor),
            emptyLbl.centerYAnchor.constraint(equalTo: holder.centerYAnchor, constant: 10),
        ])
        return (holder, emptyLbl)
    }

    // MARK: - Pages

    private func buildGeneralPage() -> NSView {
        let page = NSStackView()
        page.orientation = .vertical
        page.alignment = .leading
        page.spacing = 14

        page.addArrangedSubview(makePageHeader(
            title: "Cơ bản",
            subtitle: "Kiểu gõ, phím tắt chuyển đổi và quy tắc bỏ dấu tiếng Việt."
        ))

        let enSw = makeSwitch(state.enabled)
        self.enabledSwitch = enSw

        let seg = NSSegmentedControl(labels: ["Telex", "VNI", "VIQR"], trackingMode: .selectOne, target: self, action: #selector(generalChanged))
        seg.segmentStyle = .rounded
        seg.selectedSegment = Int(min(state.method, 2))
        seg.widthAnchor.constraint(equalToConstant: 186).isActive = true
        self.methodSegment = seg

        let hkPop = NSPopUpButton(frame: .zero, pullsDown: false)
        let hotkeys = ["opt+z", "ctrl+shift", "ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
        hkPop.addItems(withTitles: ["Option + Z", "Control + Shift", "Control + Option + E", "Control + Shift + E", "Command + Shift + E"])
        if let idx = hotkeys.firstIndex(of: state.toggleHotkey) { hkPop.selectItem(at: idx) }
        hkPop.target = self; hkPop.action = #selector(generalChanged)
        hkPop.widthAnchor.constraint(equalToConstant: 186).isActive = true
        self.hotkeyPopUp = hkPop

        let card1 = makeCard(rows: [
            makeRow(title: "Bật gõ tiếng Việt", subtitle: "Tự động ghi nhớ trạng thái V/E theo từng ứng dụng", control: enSw),
            makeRow(title: "Kiểu gõ", subtitle: "Telex mở rộng hỗ trợ w/]/[ → ư/ơ và hoàn tác đúp phím", control: seg),
            makeRow(title: "Phím tắt chuyển V ↔ E", control: hkPop),
        ])
        page.addArrangedSubview(card1)
        card1.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let toneSw = makeSwitch(state.modernTone)
        self.modernToneSwitch = toneSw
        let srSw = makeSwitch(state.smartRestore)
        self.smartRestoreSwitch = srSw
        let acSw = makeSwitch(state.autoCorrect)
        self.autoCorrectSwitch = acSw

        let card2 = makeCard(rows: [
            makeRow(title: "Đặt dấu kiểu mới", subtitle: "Bật: hoà, khoẻ, thuý · Tắt: hòa, khỏe, thúy", control: toneSw),
            makeRow(title: "Smart Restore thông minh", subtitle: "Tự giữ nguyên 12.112 từ tiếng Anh, mã nguồn, URL", control: srSw),
            makeRow(title: "Tự động sửa lỗi chính tả", subtitle: "Bảo vệ 19.503 âm tiết Việt · Sửa đảo phím & g/gh", control: acSw),
        ])
        page.addArrangedSubview(card2)
        card2.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true
        return page
    }

    private func buildMacrosPage() -> NSView {
        let page = NSStackView()
        page.orientation = .vertical
        page.alignment = .leading
        page.spacing = 12

        page.addArrangedSubview(makePageHeader(
            title: "Gõ tắt",
            subtitle: "Tự động mở rộng từ viết tắt khi kết thúc bằng phím Space."
        ))

        let mSw = makeSwitch(state.macroEnabled)
        self.macroEnabledSwitch = mSw
        let card = makeCard(rows: [makeRow(title: "Bật tính năng gõ tắt (Macro)", control: mSw)])
        page.addArrangedSubview(card)
        card.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let kField = NSTextField(string: "")
        kField.placeholderString = "Từ tắt (vd: vn)"
        kField.bezelStyle = .roundedBezel
        kField.widthAnchor.constraint(equalToConstant: 120).isActive = true

        let vField = NSTextField(string: "")
        vField.placeholderString = "Nội dung thay thế (vd: Việt Nam)"
        vField.bezelStyle = .roundedBezel

        let addBtn = NSButton(title: "Thêm", target: self, action: #selector(addMacroClicked))
        addBtn.bezelStyle = .rounded
        addBtn.keyEquivalent = "\r"

        let delBtn = NSButton(title: "Xóa", target: self, action: #selector(removeMacroClicked))
        delBtn.bezelStyle = .rounded
        self.macroKeyField = kField; self.macroValField = vField

        let inputRow = NSStackView(views: [kField, vField, addBtn, delBtn])
        inputRow.orientation = .horizontal
        inputRow.spacing = 8
        inputRow.setContentHuggingPriority(.required, for: .vertical)
        page.addArrangedSubview(inputRow)
        inputRow.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let table = NSTableView()
        let c1 = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("k")); c1.title = "Từ viết tắt"; c1.width = 120
        let c2 = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("v")); c2.title = "Nội dung thay thế"; c2.width = 320
        table.addTableColumn(c1); table.addTableColumn(c2)
        table.columnAutoresizingStyle = .lastColumnOnlyAutoresizingStyle
        table.usesAlternatingRowBackgroundColors = true
        table.backgroundColor = .clear
        table.rowHeight = 26
        table.dataSource = self; table.delegate = self
        self.macroTable = table

        let (tblWrap, emptyLbl) = wrapTable(table, emptyText: "Chưa có từ gõ tắt nào — Nhập từ viết tắt ở phía trên để thêm.", minHeight: 190)
        self.macroEmptyLabel = emptyLbl
        emptyLbl.isHidden = !sortedMacroKeys.isEmpty
        page.addArrangedSubview(tblWrap)
        tblWrap.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true
        return page
    }

    private func buildAppsPage() -> NSView {
        let page = NSStackView()
        page.orientation = .vertical
        page.alignment = .leading
        page.spacing = 12

        page.addArrangedSubview(makePageHeader(
            title: "Ứng dụng & Tương thích",
            subtitle: "Bảo vệ ô mật khẩu, điều khiển máy từ xa và danh sách loại trừ."
        ))

        let secBadge = NSTextField(labelWithString: "Luôn bật")
        secBadge.textColor = .systemGreen
        secBadge.font = NSFont.systemFont(ofSize: 12, weight: .semibold)

        let remotePop = NSPopUpButton(frame: .zero, pullsDown: false)
        remotePop.addItems(withTitles: [
            "Tự nhường máy kia (PassThrough)",
            "Gõ tại máy này (SafeCommit)",
        ])
        remotePop.selectItem(at: Int(min(state.remoteMode, 1)))
        remotePop.target = self; remotePop.action = #selector(generalChanged)
        remotePop.widthAnchor.constraint(equalToConstant: 220).isActive = true
        self.remoteModePopUp = remotePop

        let card = makeCard(rows: [
            makeRow(title: "Bảo vệ ô mật khẩu", subtitle: "Tự động PassThrough khi Secure Event Input đang bật", control: secBadge),
            makeRow(title: "Điều khiển từ xa (Remote / VM)", subtitle: "Chống đụng 2 bộ gõ trên RDP, RustDesk, Chrome Remote", control: remotePop),
        ])
        page.addArrangedSubview(card)
        card.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let appPop = NSPopUpButton(frame: .zero, pullsDown: false)
        let apps = NSWorkspace.shared.runningApplications
            .filter { $0.activationPolicy == .regular && $0.bundleIdentifier != nil }
            .sorted { ($0.localizedName ?? "") < ($1.localizedName ?? "") }
        runningBundleIds = apps.compactMap { $0.bundleIdentifier }
        for a in apps {
            appPop.addItem(withTitle: a.localizedName ?? (a.bundleIdentifier ?? ""))
        }
        self.runningAppsPopUp = appPop

        let addBtn = NSButton(title: "Loại trừ", target: self, action: #selector(addBypassApp))
        addBtn.bezelStyle = .rounded
        let delBtn = NSButton(title: "Xóa", target: self, action: #selector(removeBypassApp))
        delBtn.bezelStyle = .rounded
        let pickRow = NSStackView(views: [appPop, addBtn, delBtn])
        pickRow.orientation = .horizontal
        pickRow.spacing = 8
        pickRow.setContentHuggingPriority(.required, for: .vertical)
        page.addArrangedSubview(pickRow)
        pickRow.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let table = NSTableView()
        let col = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("app"))
        col.title = "Ứng dụng luôn chuyển sang Tiếng Anh (Bypass)"
        col.width = 440
        table.addTableColumn(col)
        table.columnAutoresizingStyle = .lastColumnOnlyAutoresizingStyle
        table.usesAlternatingRowBackgroundColors = true
        table.backgroundColor = .clear
        table.rowHeight = 26
        table.dataSource = self; table.delegate = self
        self.bypassTable = table

        let (tblWrap, emptyLbl) = wrapTable(table, emptyText: "Chưa có ứng dụng nào bị loại trừ.", minHeight: 145)
        self.bypassEmptyLabel = emptyLbl
        emptyLbl.isHidden = !state.bypassApps.isEmpty
        page.addArrangedSubview(tblWrap)
        tblWrap.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true
        return page
    }

    private func buildSystemPage() -> NSView {
        let page = NSStackView()
        page.orientation = .vertical
        page.alignment = .leading
        page.spacing = 14

        page.addArrangedSubview(makePageHeader(
            title: "Hệ thống & Công cụ",
            subtitle: "Khởi động cùng macOS, cập nhật tự động và chuyển bảng mã."
        ))

        let loginSw = makeSwitch(state.launchAtLogin)
        self.launchAtLoginSwitch = loginSw

        let badgePop = NSPopUpButton(frame: .zero, pullsDown: false)
        badgePop.addItems(withTitles: ["Chữ V / E tối giản", "Biểu tượng màu V / E"])
        badgePop.selectItem(at: Int(min(state.badgeStyle, 1)))
        badgePop.target = self; badgePop.action = #selector(generalChanged)
        badgePop.widthAnchor.constraint(equalToConstant: 190).isActive = true
        self.badgeStylePopUp = badgePop

        let axBtn = NSButton(title: "Mở Accessibility…", target: self, action: #selector(openAccessibility))
        axBtn.bezelStyle = .rounded

        let autoUpdSw = makeSwitch(state.autoUpdate)
        self.autoUpdateSwitch = autoUpdSw
        let updBtn = NSButton(title: "Kiểm tra ngay", target: self, action: #selector(checkUpdatesClicked))
        updBtn.bezelStyle = .rounded
        let updCtrl = NSStackView(views: [autoUpdSw, updBtn])
        updCtrl.orientation = .horizontal
        updCtrl.spacing = 10

        let card1 = makeCard(rows: [
            makeRow(title: "Tự khởi động cùng macOS", subtitle: "Tự mở nền khi đăng nhập hệ thống", control: loginSw),
            makeRow(title: "Biểu tượng thanh menu", control: badgePop),
            makeRow(title: "Quyền Trợ năng (Accessibility)", control: axBtn),
            makeRow(title: "Tự động cập nhật (Auto-Update)", subtitle: "Kiểm tra & xác thực SHA-256 từ GitHub Releases", control: updCtrl),
        ])
        page.addArrangedSubview(card1)
        card1.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        page.addArrangedSubview(makeSectionTitle("Chuyển bảng mã Clipboard"))

        let b1 = NSButton(title: "Unicode → TCVN3", target: self, action: #selector(convUniToTcvn3)); b1.bezelStyle = .rounded
        let b2 = NSButton(title: "TCVN3 → Unicode", target: self, action: #selector(convTcvn3ToUni)); b2.bezelStyle = .rounded
        let b3 = NSButton(title: "Unicode → VNI", target: self, action: #selector(convUniToVni)); b3.bezelStyle = .rounded
        let convStack = NSStackView(views: [b1, b2, b3])
        convStack.orientation = .horizontal
        convStack.spacing = 8
        let card2 = makeCard(rows: [makeRow(title: "Chuyển đổi nhanh", control: convStack)])
        page.addArrangedSubview(card2)
        card2.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let toast = NSTextField(labelWithString: "")
        toast.font = NSFont.systemFont(ofSize: 12, weight: .medium)
        toast.textColor = .systemGreen
        self.toastLabel = toast
        page.addArrangedSubview(toast)
        return page
    }

    // MARK: - Actions

    private func selectTab(_ index: Int) {
        for (i, row) in sidebarRows.enumerated() {
            row.isSelectedItem = (i == index)
        }
        for (i, v) in tabViews.enumerated() {
            v.isHidden = (i != index)
        }
    }

    @objc private func sidebarClicked(_ sender: AppleSidebarRow) {
        selectTab(sender.indexTag)
    }

    @objc private func generalChanged() {
        let hotkeys = ["opt+z", "ctrl+shift", "ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
        state.enabled = (enabledSwitch?.state == .on)
        state.method = UInt8(max(0, methodSegment?.selectedSegment ?? 0))
        state.modernTone = (modernToneSwitch?.state == .on)
        state.smartRestore = (smartRestoreSwitch?.state == .on)
        state.autoCorrect = (autoCorrectSwitch?.state == .on)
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
        macroTable?.reloadData()
        macroEmptyLabel?.isHidden = !sortedMacroKeys.isEmpty
        onApply?(state)
    }

    @objc private func removeMacroClicked() {
        guard let row = macroTable?.selectedRow, row >= 0, row < sortedMacroKeys.count else { return }
        state.macros.removeValue(forKey: sortedMacroKeys[row])
        sortedMacroKeys = state.macros.keys.sorted()
        macroTable?.reloadData()
        macroEmptyLabel?.isHidden = !sortedMacroKeys.isEmpty
        onApply?(state)
    }

    @objc private func addBypassApp() {
        guard let idx = runningAppsPopUp?.indexOfSelectedItem, idx >= 0, idx < runningBundleIds.count else { return }
        let bid = runningBundleIds[idx]
        if !state.bypassApps.contains(bid) {
            state.bypassApps.append(bid)
            bypassTable?.reloadData()
            bypassEmptyLabel?.isHidden = !state.bypassApps.isEmpty
            onApply?(state)
        }
    }

    @objc private func removeBypassApp() {
        guard let row = bypassTable?.selectedRow, row >= 0, row < state.bypassApps.count else { return }
        state.bypassApps.remove(at: row)
        bypassTable?.reloadData()
        bypassEmptyLabel?.isHidden = !state.bypassApps.isEmpty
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

    @objc private func exportDiagClicked() { onExportDiag?(); showToast("✓ Đã xuất ~/Desktop/ev-diagnostics.json") }
    @objc private func convUniToTcvn3() { onConvertClipboard?(0); showToast("✓ Đã chuyển Clipboard sang TCVN3") }
    @objc private func convTcvn3ToUni() { onConvertClipboard?(1); showToast("✓ Đã chuyển Clipboard sang Unicode") }
    @objc private func convUniToVni() { onConvertClipboard?(2); showToast("✓ Đã chuyển Clipboard sang VNI Windows") }

    // MARK: - TableView

    func numberOfRows(in tableView: NSTableView) -> Int {
        if tableView === macroTable { return sortedMacroKeys.count }
        if tableView === bypassTable { return state.bypassApps.count }
        return 0
    }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let cell = NSTextField(labelWithString: "")
        cell.font = NSFont.systemFont(ofSize: 12.5)
        cell.lineBreakMode = .byTruncatingTail
        if tableView === macroTable {
            let k = sortedMacroKeys[row]
            cell.stringValue = (tableColumn?.identifier.rawValue == "k") ? k : (state.macros[k] ?? "")
        } else if tableView === bypassTable {
            cell.stringValue = state.bypassApps[row]
        }
        return cell
    }
}
