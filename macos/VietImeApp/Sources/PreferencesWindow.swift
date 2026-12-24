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
    var uiLanguage: String // "auto" | "vi" | "en"
    var appearanceMode: UInt8 // 0 = System, 1 = Light, 2 = Dark
    var macros: [String: String]
    var bypassApps: [String]
}

/// Zero-dependency bilingual (Vietnamese / English) helper following macOS locale by default.
enum EVL10n {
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

/// Authentic macOS Tahoe Liquid Glass grouped card: continuous squircle (14pt), frosted surface,
/// luminous specular rim, and subtle ambient elevation shadow (zero nested double-border artifacts).
private final class AppleGroupedCardView: NSView {
    override var wantsUpdateLayer: Bool { true }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        layer?.cornerRadius = 14
        layer?.cornerCurve = .continuous
        layer?.masksToBounds = false
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func updateLayer() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let isDark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            let highContrast = NSWorkspace.shared.accessibilityDisplayShouldIncreaseContrast
            layer?.backgroundColor = (isDark
                ? NSColor(calibratedRed: 0.16, green: 0.165, blue: 0.18, alpha: 0.82)
                : NSColor(calibratedWhite: 1.0, alpha: 0.90)
            ).cgColor
            layer?.borderWidth = highContrast ? 1.5 : (isDark ? 0.85 : 1.0)
            layer?.borderColor = (isDark
                ? NSColor(calibratedWhite: 1.0, alpha: highContrast ? 0.38 : 0.16)
                : NSColor(calibratedWhite: 0.0, alpha: highContrast ? 0.32 : 0.09)
            ).cgColor
            layer?.shadowColor = NSColor.black.cgColor
            layer?.shadowOpacity = isDark ? 0.28 : 0.065
            layer?.shadowRadius = isDark ? 14 : 10
            layer?.shadowOffset = NSSize(width: 0, height: -2)
        }
    }
}

/// Subtle frosted glass pill for the sidebar brand header.
private final class AppleGlassPillView: NSView {
    override var wantsUpdateLayer: Bool { true }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        layer?.cornerRadius = 13
        layer?.cornerCurve = .continuous
        layer?.masksToBounds = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func updateLayer() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let isDark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            layer?.backgroundColor = (isDark
                ? NSColor(calibratedWhite: 1.0, alpha: 0.075)
                : NSColor(calibratedWhite: 1.0, alpha: 0.62)
            ).cgColor
            layer?.borderWidth = 0.75
            layer?.borderColor = (isDark
                ? NSColor(calibratedWhite: 1.0, alpha: 0.14)
                : NSColor(calibratedWhite: 0.0, alpha: 0.07)
            ).cgColor
        }
    }
}

/// Interactive row container with subtle macOS Tahoe Liquid Glass hover feedback.
private final class AppleInteractiveRowView: NSView {
    private var trackingArea: NSTrackingArea?
    private var isHovered = false {
        didSet { updateHover() }
    }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        layer?.cornerRadius = 10
        layer?.cornerCurve = .continuous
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
    override func viewDidChangeEffectiveAppearance() { super.viewDidChangeEffectiveAppearance(); updateHover() }

    private func updateHover() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let isDark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            layer?.backgroundColor = isHovered
                ? NSColor.labelColor.withAlphaComponent(isDark ? 0.045 : 0.03).cgColor
                : NSColor.clear.cgColor
        }
    }
}

/// Dynamic Apple Liquid Glass detail canvas with soft tinted backdrop for crisp floating glass cards.
private final class AppleDetailCanvasView: NSVisualEffectView {
    private let tintLayer = CALayer()

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        material = .underWindowBackground
        blendingMode = .behindWindow
        state = .active
        wantsLayer = true
        layer?.addSublayer(tintLayer)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func layout() {
        super.layout()
        tintLayer.frame = bounds
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let isDark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            tintLayer.backgroundColor = (isDark
                ? NSColor(calibratedRed: 0.09, green: 0.095, blue: 0.11, alpha: 0.72)
                : NSColor(calibratedRed: 0.945, green: 0.955, blue: 0.975, alpha: 0.78)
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
            let isDark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            layer?.backgroundColor = (isDark
                ? NSColor(calibratedWhite: 1.0, alpha: 0.12)
                : NSColor(calibratedWhite: 0.0, alpha: 0.12)
            ).cgColor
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
        self.layer?.cornerRadius = 10
        self.layer?.cornerCurve = .continuous
        self.translatesAutoresizingMaskIntoConstraints = false
        self.heightAnchor.constraint(equalToConstant: 36).isActive = true
        self.setAccessibilityElement(true)
        self.setAccessibilityRole(.radioButton)
        self.setAccessibilityTitle(title)

        badgeView.wantsLayer = true
        badgeView.layer?.cornerRadius = 7
        badgeView.layer?.cornerCurve = .continuous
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
            let isDark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            if isSelectedItem {
                // Refined macOS Tahoe Liquid Glass tinted selection pill
                layer?.backgroundColor = NSColor.controlAccentColor
                    .withAlphaComponent(isDark ? 0.28 : 0.15).cgColor
                layer?.borderWidth = 0.75
                layer?.borderColor = NSColor.controlAccentColor
                    .withAlphaComponent(isDark ? 0.45 : 0.26).cgColor
                badgeView.layer?.backgroundColor = badgeColor.cgColor
                iconView.contentTintColor = .white
                titleLabel.textColor = isDark ? .white : NSColor.controlAccentColor
                titleLabel.font = NSFont.systemFont(ofSize: 13.5, weight: .semibold)
            } else {
                layer?.backgroundColor = isHovered
                    ? NSColor.labelColor.withAlphaComponent(isDark ? 0.08 : 0.05).cgColor
                    : NSColor.clear.cgColor
                layer?.borderWidth = 0
                badgeView.layer?.backgroundColor = badgeColor.withAlphaComponent(0.92).cgColor
                iconView.contentTintColor = .white
                titleLabel.textColor = .labelColor
                titleLabel.font = NSFont.systemFont(ofSize: 13.5, weight: .regular)
            }
        }
    }
}

/// Custom NSWindow enabling standard macOS shortcuts (⌘1-⌘4 switch tabs, ⌘W / Esc close).
private final class EVSettingsWindow: NSWindow {
    var onSelectTab: ((Int) -> Void)?

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        let flags = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        if flags == .command, let ch = event.charactersIgnoringModifiers?.lowercased() {
            switch ch {
            case "1": onSelectTab?(0); return true
            case "2": onSelectTab?(1); return true
            case "3": onSelectTab?(2); return true
            case "4": onSelectTab?(3); return true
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

/// Authentic macOS Sequoia/Tahoe System Settings window for EV (Bilingual VI/EN + Light/Dark/System).
final class EVPreferencesWindowController: NSWindowController, NSWindowDelegate, NSTableViewDataSource, NSTableViewDelegate {
    private var state: EVPrefsState
    private var onApply: ((EVPrefsState) -> Void)?
    private var onExportDiag: (() -> Void)?
    private var onConvertClipboard: ((UInt8) -> Void)?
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
    private var lastTrustedState: Bool?

    private func L(_ vi: String, _ en: String) -> String {
        EVL10n.t(state.uiLanguage, vi: vi, en: en)
    }

    init(
        state: EVPrefsState,
        onApply: @escaping (EVPrefsState) -> Void,
        onExportDiag: @escaping () -> Void = {},
        onConvertClipboard: @escaping (UInt8) -> Void = { _ in },
        onCheckUpdates: @escaping () -> Void = {},
        onWindowClose: @escaping () -> Void = {}
    ) {
        self.state = state
        self.onApply = onApply
        self.onExportDiag = onExportDiag
        self.onConvertClipboard = onConvertClipboard
        self.onCheckUpdates = onCheckUpdates
        self.onWindowClose = onWindowClose
        self.sortedMacroKeys = state.macros.keys.sorted()

        let win = EVSettingsWindow(
            contentRect: NSRect(x: 0, y: 0, width: 724, height: 532),
            styleMask: [.titled, .closable, .miniaturizable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        win.title = EVL10n.t(state.uiLanguage, vi: "Cài đặt EV", en: "EV Settings")
        win.titlebarAppearsTransparent = true
        win.titleVisibility = .hidden
        win.isMovableByWindowBackground = true
        win.isOpaque = false
        win.backgroundColor = .clear
        win.center()
        super.init(window: win)
        win.onSelectTab = { [weak self] idx in self?.selectTab(idx) }
        win.delegate = self
        EVL10n.applyAppearance(state.appearanceMode)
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

    private func rebuildEntireUI() {
        guard let content = window?.contentView else { return }
        content.subviews.forEach { $0.removeFromSuperview() }
        sidebarRows.removeAll()
        tabViews.removeAll()
        window?.title = L("Cài đặt EV", "EV Settings")
        buildWindow()
    }

    private func buildWindow() {
        guard let content = window?.contentView else { return }

        // 1. True macOS Tahoe Liquid Glass translucent sidebar (refracts desktop wallpaper behind window)
        let sidebar = NSVisualEffectView()
        sidebar.material = .sidebar
        sidebar.blendingMode = .behindWindow
        sidebar.state = .active
        sidebar.translatesAutoresizingMaskIntoConstraints = false
        content.addSubview(sidebar)

        // Crisp 0.5pt luminous vertical hairline
        let vDivider = NSView()
        vDivider.wantsLayer = true
        vDivider.layer?.backgroundColor = NSColor.separatorColor.withAlphaComponent(0.55).cgColor
        vDivider.translatesAutoresizingMaskIntoConstraints = false
        content.addSubview(vDivider)

        // 2. Right Liquid Glass translucent backdrop with elevated floating cards
        let detail = AppleDetailCanvasView()
        detail.translatesAutoresizingMaskIntoConstraints = false
        content.addSubview(detail)
        self.detailContainer = detail

        NSLayoutConstraint.activate([
            sidebar.topAnchor.constraint(equalTo: content.topAnchor),
            sidebar.bottomAnchor.constraint(equalTo: content.bottomAnchor),
            sidebar.leadingAnchor.constraint(equalTo: content.leadingAnchor),
            sidebar.widthAnchor.constraint(equalToConstant: 206),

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
            v.wantsLayer = true
            v.isHidden = true
            detail.addSubview(v)
            var constraints = [
                v.topAnchor.constraint(equalTo: detail.topAnchor, constant: 26),
                v.leadingAnchor.constraint(equalTo: detail.leadingAnchor, constant: 26),
                v.trailingAnchor.constraint(equalTo: detail.trailingAnchor, constant: -26),
            ]
            if idx == 1 || idx == 2 {
                constraints.append(v.bottomAnchor.constraint(equalTo: detail.bottomAnchor, constant: -22))
            }
            NSLayoutConstraint.activate(constraints)
        }
        selectTab(selectedTabIndex)
    }

    private func buildSidebarContent(in sidebar: NSView) {
        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 3
        stack.translatesAutoresizingMaskIntoConstraints = false
        sidebar.addSubview(stack)

        // Frosted Liquid Glass brand header pill below traffic lights
        let brandPill = AppleGlassPillView()
        brandPill.translatesAutoresizingMaskIntoConstraints = false

        let brandRow = NSStackView()
        brandRow.orientation = .horizontal
        brandRow.alignment = .centerY
        brandRow.spacing = 10
        brandRow.translatesAutoresizingMaskIntoConstraints = false

        let iconView = NSImageView()
        iconView.image = NSApp.applicationIconImage
        iconView.translatesAutoresizingMaskIntoConstraints = false
        iconView.widthAnchor.constraint(equalToConstant: 38).isActive = true
        iconView.heightAnchor.constraint(equalToConstant: 38).isActive = true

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

        brandPill.addSubview(brandRow)
        NSLayoutConstraint.activate([
            brandRow.topAnchor.constraint(equalTo: brandPill.topAnchor, constant: 8),
            brandRow.bottomAnchor.constraint(equalTo: brandPill.bottomAnchor, constant: -8),
            brandRow.leadingAnchor.constraint(equalTo: brandPill.leadingAnchor, constant: 10),
            brandRow.trailingAnchor.constraint(equalTo: brandPill.trailingAnchor, constant: -10),
        ])

        stack.addArrangedSubview(brandPill)
        brandPill.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        stack.setCustomSpacing(16, after: brandPill)
        refreshAccessibilityStatus(force: true)

        let navSpecs: [(String, String, NSColor)] = [
            (L("Cơ bản", "General"), "keyboard.fill", .systemBlue),
            (L("Gõ tắt", "Text Macros"), "text.badge.plus", .systemIndigo),
            (L("Ứng dụng", "Applications"), "app.badge.checkmark.fill", .systemGreen),
            (L("Hệ thống", "System"), "gearshape.fill", .systemGray),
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
        s.setContentHuggingPriority(.required, for: .vertical)
        let t = NSTextField(labelWithString: title)
        t.font = NSFont.systemFont(ofSize: 22, weight: .bold)
        let sub = NSTextField(labelWithString: subtitle)
        sub.font = NSFont.systemFont(ofSize: 12.5)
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
        let container = AppleInteractiveRowView()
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
        t.font = NSFont.systemFont(ofSize: 13.5, weight: .medium)
        t.textColor = .labelColor
        textStack.addArrangedSubview(t)

        if let sub = subtitle {
            let s = NSTextField(labelWithString: sub)
            s.font = NSFont.systemFont(ofSize: 11.5)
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
            title: L("Cơ bản", "General"),
            subtitle: L(
                "Kiểu gõ, phím tắt chuyển đổi và quy tắc bỏ dấu tiếng Việt.",
                "Input method, toggle shortcut, and Vietnamese diacritic rules."
            )
        ))

        let enSw = makeSwitch(state.enabled)
        self.enabledSwitch = enSw

        let seg = NSSegmentedControl(labels: ["Telex", "VNI", "VIQR"], trackingMode: .selectOne, target: self, action: #selector(generalChanged))
        seg.segmentStyle = .rounded
        seg.selectedSegment = Int(min(state.method, 2))
        seg.widthAnchor.constraint(equalToConstant: 204).isActive = true
        self.methodSegment = seg

        let hkPop = NSPopUpButton(frame: .zero, pullsDown: false)
        let hotkeys = ["opt+z", "ctrl+shift", "ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
        hkPop.addItems(withTitles: ["Option + Z", "Control + Shift", "Control + Option + E", "Control + Shift + E", "Command + Shift + E"])
        if let idx = hotkeys.firstIndex(of: state.toggleHotkey) { hkPop.selectItem(at: idx) }
        hkPop.target = self; hkPop.action = #selector(generalChanged)
        hkPop.widthAnchor.constraint(equalToConstant: 204).isActive = true
        self.hotkeyPopUp = hkPop

        let card1 = makeCard(rows: [
            makeRow(
                title: L("Bật gõ tiếng Việt", "Enable Vietnamese Input"),
                subtitle: L("Tự động ghi nhớ trạng thái V/E theo từng ứng dụng", "Automatically remembers V/E state per application"),
                control: enSw
            ),
            makeRow(
                title: L("Kiểu gõ", "Input Method"),
                subtitle: L("Telex mở rộng hỗ trợ w/]/[ → ư/ơ và hoàn tác đúp phím", "Extended Telex supports w/]/[ → ư/ơ and double-key undo"),
                control: seg
            ),
            makeRow(
                title: L("Phím tắt chuyển V ↔ E", "Toggle Shortcut (V ↔ E)"),
                control: hkPop
            ),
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
            makeRow(
                title: L("Đặt dấu kiểu mới", "Modern Tone Placement"),
                subtitle: L("Bật: hoà, khoẻ, thuý · Tắt: hòa, khỏe, thúy", "On: hoà, khoẻ, thuý · Off: hòa, khỏe, thúy"),
                control: toneSw
            ),
            makeRow(
                title: L("Smart Restore thông minh", "Smart English Restore"),
                subtitle: L("Tự giữ nguyên 176.634 từ tiếng Anh, mã nguồn, URL", "Preserves 176,634 English words, code identifiers & URLs"),
                control: srSw
            ),
            makeRow(
                title: L("Tự động sửa lỗi chính tả", "Vietnamese Auto-Correct"),
                subtitle: L("Bảo vệ 20.760 âm tiết Việt · Sửa đảo phím & g/gh", "Protects 20,760 VN syllables · Fixes transpositions & g/gh"),
                control: acSw
            ),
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
            title: L("Gõ tắt", "Text Macros"),
            subtitle: L("Tự động mở rộng từ viết tắt khi kết thúc bằng phím Space.", "Automatically expands abbreviations when pressing Space.")
        ))

        let mSw = makeSwitch(state.macroEnabled)
        self.macroEnabledSwitch = mSw
        let card = makeCard(rows: [makeRow(title: L("Bật tính năng gõ tắt (Macro)", "Enable Text Macros"), control: mSw)])
        page.addArrangedSubview(card)
        card.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let kField = NSTextField(string: "")
        kField.placeholderString = L("Từ tắt (vd: vn)", "Shortcut (e.g. vn)")
        kField.bezelStyle = .roundedBezel
        kField.widthAnchor.constraint(equalToConstant: 126).isActive = true

        let vField = NSTextField(string: "")
        vField.placeholderString = L("Nội dung thay thế (vd: Việt Nam)", "Expansion (e.g. Việt Nam)")
        vField.bezelStyle = .roundedBezel

        let addBtn = NSButton(title: L("Thêm", "Add"), target: self, action: #selector(addMacroClicked))
        addBtn.bezelStyle = .rounded
        addBtn.keyEquivalent = "\r"

        let delBtn = NSButton(title: L("Xóa", "Delete"), target: self, action: #selector(removeMacroClicked))
        delBtn.bezelStyle = .rounded
        self.macroKeyField = kField; self.macroValField = vField

        let inputRow = NSStackView(views: [kField, vField, addBtn, delBtn])
        inputRow.orientation = .horizontal
        inputRow.spacing = 8
        inputRow.setContentHuggingPriority(.required, for: .vertical)
        page.addArrangedSubview(inputRow)
        inputRow.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let table = NSTableView()
        let c1 = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("k")); c1.title = L("Từ viết tắt", "Shortcut"); c1.width = 126
        let c2 = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("v")); c2.title = L("Nội dung thay thế", "Replacement"); c2.width = 320
        table.addTableColumn(c1); table.addTableColumn(c2)
        table.columnAutoresizingStyle = .lastColumnOnlyAutoresizingStyle
        table.usesAlternatingRowBackgroundColors = true
        table.backgroundColor = .clear
        table.rowHeight = 26
        table.dataSource = self; table.delegate = self
        self.macroTable = table

        let (tblWrap, emptyLbl) = wrapTable(
            table,
            emptyText: L("Chưa có từ gõ tắt nào — Nhập từ viết tắt ở phía trên để thêm.", "No macros yet — Enter a shortcut above to add one."),
            minHeight: 210
        )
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
            title: L("Ứng dụng & Tương thích", "Applications & Compatibility"),
            subtitle: L("Bảo vệ ô mật khẩu, điều khiển máy từ xa và danh sách loại trừ.", "Password protection, Remote Desktop safety, and app exclusions.")
        ))

        let secBadge = NSTextField(labelWithString: L("Luôn bật", "Always On"))
        secBadge.textColor = .systemGreen
        secBadge.font = NSFont.systemFont(ofSize: 12, weight: .semibold)

        let remotePop = NSPopUpButton(frame: .zero, pullsDown: false)
        remotePop.addItems(withTitles: [
            L("Tự nhường máy kia (PassThrough)", "Yield to Remote (PassThrough)"),
            L("Gõ tại máy này (SafeCommit)", "Type Locally (SafeCommit)"),
        ])
        remotePop.selectItem(at: Int(min(state.remoteMode, 1)))
        remotePop.target = self; remotePop.action = #selector(generalChanged)
        remotePop.widthAnchor.constraint(equalToConstant: 224).isActive = true
        self.remoteModePopUp = remotePop

        let card = makeCard(rows: [
            makeRow(
                title: L("Bảo vệ ô mật khẩu", "Password Field Protection"),
                subtitle: L("Tự động PassThrough khi Secure Event Input đang bật", "Auto PassThrough whenever Secure Event Input is active"),
                control: secBadge
            ),
            makeRow(
                title: L("Điều khiển từ xa (Remote / VM)", "Remote Desktop & VMs"),
                subtitle: L("Chống đụng 2 bộ gõ trên RDP, RustDesk, Chrome Remote", "Prevents double-IME conflicts on RDP, RustDesk & VNC"),
                control: remotePop
            ),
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

        let addBtn = NSButton(title: L("Loại trừ", "Exclude"), target: self, action: #selector(addBypassApp))
        addBtn.bezelStyle = .rounded
        let delBtn = NSButton(title: L("Xóa", "Remove"), target: self, action: #selector(removeBypassApp))
        delBtn.bezelStyle = .rounded
        let pickRow = NSStackView(views: [appPop, addBtn, delBtn])
        pickRow.orientation = .horizontal
        pickRow.spacing = 8
        pickRow.setContentHuggingPriority(.required, for: .vertical)
        page.addArrangedSubview(pickRow)
        pickRow.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let table = NSTableView()
        let col = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("app"))
        col.title = L("Ứng dụng luôn chuyển sang Tiếng Anh (Bypass)", "Excluded Applications (Always English)")
        col.width = 446
        table.addTableColumn(col)
        table.columnAutoresizingStyle = .lastColumnOnlyAutoresizingStyle
        table.usesAlternatingRowBackgroundColors = true
        table.backgroundColor = .clear
        table.rowHeight = 26
        table.dataSource = self; table.delegate = self
        self.bypassTable = table

        let (tblWrap, emptyLbl) = wrapTable(
            table,
            emptyText: L("Chưa có ứng dụng nào bị loại trừ.", "No excluded applications."),
            minHeight: 170
        )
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
        page.spacing = 12

        page.addArrangedSubview(makePageHeader(
            title: L("Hệ thống & Giao diện", "System & Appearance"),
            subtitle: L("Ngôn ngữ hiển thị, giao diện sáng/tối, khởi động và chuyển mã.", "Language, Light/Dark appearance, startup, and charset tools.")
        ))

        // Card 1: Appearance & Language (defaults to System)
        let appSeg = NSSegmentedControl(
            labels: [L("Hệ thống", "System"), L("Sáng", "Light"), L("Tối", "Dark")],
            trackingMode: .selectOne,
            target: self,
            action: #selector(appearanceChanged)
        )
        appSeg.segmentStyle = .rounded
        appSeg.selectedSegment = Int(min(state.appearanceMode, 2))
        appSeg.widthAnchor.constraint(equalToConstant: 204).isActive = true
        self.appearanceSegment = appSeg

        let langPop = NSPopUpButton(frame: .zero, pullsDown: false)
        langPop.addItems(withTitles: [
            L("Theo hệ điều hành", "Follow System"),
            "Tiếng Việt",
            "English",
        ])
        switch state.uiLanguage {
        case "vi": langPop.selectItem(at: 1)
        case "en": langPop.selectItem(at: 2)
        default: langPop.selectItem(at: 0)
        }
        langPop.target = self; langPop.action = #selector(languageChanged)
        langPop.widthAnchor.constraint(equalToConstant: 204).isActive = true
        self.languagePopUp = langPop

        let appearanceCard = makeCard(rows: [
            makeRow(
                title: L("Giao diện", "Appearance"),
                subtitle: L("Mặc định tự đổi Sáng / Tối theo macOS", "Defaults to macOS Light / Dark mode"),
                control: appSeg
            ),
            makeRow(
                title: L("Ngôn ngữ ứng dụng", "App Language"),
                control: langPop
            ),
        ])
        page.addArrangedSubview(appearanceCard)
        appearanceCard.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        // Card 2: System integration
        let loginSw = makeSwitch(state.launchAtLogin)
        self.launchAtLoginSwitch = loginSw

        let badgePop = NSPopUpButton(frame: .zero, pullsDown: false)
        badgePop.addItems(withTitles: [
            L("Chữ V / E tối giản", "Minimal V / E Glyph"),
            L("Biểu tượng màu V / E", "Colored V / E Badge"),
        ])
        badgePop.selectItem(at: Int(min(state.badgeStyle, 1)))
        badgePop.target = self; badgePop.action = #selector(generalChanged)
        badgePop.widthAnchor.constraint(equalToConstant: 204).isActive = true
        self.badgeStylePopUp = badgePop

        let axBtn = NSButton(title: L("Mở Accessibility…", "Open Accessibility…"), target: self, action: #selector(openAccessibility))
        axBtn.bezelStyle = .rounded

        let autoUpdSw = makeSwitch(state.autoUpdate)
        self.autoUpdateSwitch = autoUpdSw
        let updBtn = NSButton(title: L("Kiểm tra ngay", "Check Now"), target: self, action: #selector(checkUpdatesClicked))
        updBtn.bezelStyle = .rounded
        self.checkUpdateButton = updBtn
        let updCtrl = NSStackView(views: [autoUpdSw, updBtn])
        updCtrl.orientation = .horizontal
        updCtrl.spacing = 10

        let sysCard = makeCard(rows: [
            makeRow(title: L("Tự khởi động cùng macOS", "Launch at Login"), control: loginSw),
            makeRow(title: L("Biểu tượng thanh menu", "Menu Bar Icon"), control: badgePop),
            makeRow(title: L("Quyền Trợ năng (Accessibility)", "Accessibility Permission"), control: axBtn),
            makeRow(title: L("Tự động cập nhật (SHA-256)", "Auto-Update (SHA-256)"), control: updCtrl),
        ])
        page.addArrangedSubview(sysCard)
        sysCard.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        // Card 3: Clipboard charset tools
        let b1 = NSButton(title: "Uni → TCVN3", target: self, action: #selector(convUniToTcvn3)); b1.bezelStyle = .rounded
        let b2 = NSButton(title: "TCVN3 → Uni", target: self, action: #selector(convTcvn3ToUni)); b2.bezelStyle = .rounded
        let b3 = NSButton(title: "Uni → VNI", target: self, action: #selector(convUniToVni)); b3.bezelStyle = .rounded
        let convStack = NSStackView(views: [b1, b2, b3])
        convStack.orientation = .horizontal
        convStack.spacing = 8
        let toolCard = makeCard(rows: [
            makeRow(title: L("Chuyển mã Clipboard", "Clipboard Charset"), control: convStack),
        ])
        page.addArrangedSubview(toolCard)
        toolCard.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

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
                        ctx.duration = 0.14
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
        EVL10n.applyAppearance(mode)
        onApply?(state)
    }

    @objc private func languageChanged() {
        let idx = languagePopUp?.indexOfSelectedItem ?? 0
        state.uiLanguage = idx == 1 ? "vi" : (idx == 2 ? "en" : "auto")
        onApply?(state)
        rebuildEntireUI()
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

    @objc private func exportDiagClicked() { onExportDiag?(); showToast(L("✓ Đã xuất ~/Desktop/ev-diagnostics.json", "✓ Exported ~/Desktop/ev-diagnostics.json")) }
    @objc private func convUniToTcvn3() { onConvertClipboard?(0); showToast(L("✓ Đã chuyển Clipboard sang TCVN3", "✓ Converted Clipboard to TCVN3")) }
    @objc private func convTcvn3ToUni() { onConvertClipboard?(1); showToast(L("✓ Đã chuyển Clipboard sang Unicode", "✓ Converted Clipboard to Unicode")) }
    @objc private func convUniToVni() { onConvertClipboard?(2); showToast(L("✓ Đã chuyển Clipboard sang VNI Windows", "✓ Converted Clipboard to VNI Windows")) }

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
