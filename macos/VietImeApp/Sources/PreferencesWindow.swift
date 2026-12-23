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

/// Sidebar navigation button styled after Apple macOS System Settings (SF Symbol + rounded pill highlight).
private final class SidebarItemButton: NSButton {
    var isSelectedItem: Bool = false {
        didSet { updateStyle() }
    }

    init(title: String, symbol: String, tag: Int, target: AnyObject?, action: Selector?) {
        super.init(frame: .zero)
        self.tag = tag
        self.target = target
        self.action = action
        self.title = "  " + title
        self.isBordered = false
        self.wantsLayer = true
        self.layer?.cornerRadius = 7
        self.alignment = .left
        self.imagePosition = .imageLeading
        self.font = NSFont.systemFont(ofSize: 13, weight: .medium)
        self.translatesAutoresizingMaskIntoConstraints = false
        self.heightAnchor.constraint(equalToConstant: 32).isActive = true

        if let sym = NSImage(systemSymbolName: symbol, accessibilityDescription: nil) {
            let cfg = NSImage.SymbolConfiguration(pointSize: 13.5, weight: .medium)
            self.image = sym.withSymbolConfiguration(cfg)
        }
        updateStyle()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    private func updateStyle() {
        if isSelectedItem {
            layer?.backgroundColor = NSColor.controlAccentColor.withAlphaComponent(0.16).cgColor
            contentTintColor = .controlAccentColor
            attributedTitle = NSAttributedString(
                string: title,
                attributes: [
                    .font: NSFont.systemFont(ofSize: 13, weight: .semibold),
                    .foregroundColor: NSColor.controlAccentColor,
                ]
            )
        } else {
            layer?.backgroundColor = NSColor.clear.cgColor
            contentTintColor = .secondaryLabelColor
            attributedTitle = NSAttributedString(
                string: title,
                attributes: [
                    .font: NSFont.systemFont(ofSize: 13, weight: .regular),
                    .foregroundColor: NSColor.labelColor,
                ]
            )
        }
    }
}

/// Authentic Apple macOS System Settings window (translucent sidebar + clean grouped cards).
final class EVPreferencesWindowController: NSWindowController, NSTableViewDataSource, NSTableViewDelegate {
    private var state: EVPrefsState
    private var onApply: ((EVPrefsState) -> Void)?
    private var onExportDiag: (() -> Void)?
    private var onConvertClipboard: ((UInt8) -> Void)?
    private var onCheckUpdates: (() -> Void)?

    private var sidebarButtons: [SidebarItemButton] = []
    private var detailContainer: NSView?
    private var tabViews: [NSView] = []

    private var enabledSwitch: NSSwitch?
    private var methodPopUp: NSPopUpButton?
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
    private var sortedMacroKeys: [String] = []

    private var runningAppsPopUp: NSPopUpButton?
    private var runningBundleIds: [String] = []
    private var bypassTable: NSTableView?
    private var toastLabel: NSTextField?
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
            contentRect: NSRect(x: 0, y: 0, width: 600, height: 396),
            styleMask: [.titled, .closable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        win.title = "EV"
        win.titlebarAppearsTransparent = true
        win.titleVisibility = .hidden
        win.isMovableByWindowBackground = true
        win.backgroundColor = .windowBackgroundColor
        win.center()
        win.level = .floating
        super.init(window: win)
        buildWindow()
        startStatusPolling()
    }

    deinit {
        statusTimer?.invalidate()
    }

    private func startStatusPolling() {
        statusTimer?.invalidate()
        statusTimer = Timer.scheduledTimer(withTimeInterval: 1.0, repeats: true) { [weak self] _ in
            guard let self = self, let lbl = self.statusLabel else { return }
            let trusted = AXIsProcessTrusted()
            lbl.stringValue = trusted ? "● Đang hoạt động" : "● Chờ quyền"
            lbl.textColor = trusted ? .systemGreen : .systemOrange
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    private func buildWindow() {
        guard let content = window?.contentView else { return }

        // 1. Left translucent Apple sidebar
        let sidebar = NSVisualEffectView()
        sidebar.material = .sidebar
        sidebar.blendingMode = .behindWindow
        sidebar.state = .active
        sidebar.translatesAutoresizingMaskIntoConstraints = false
        content.addSubview(sidebar)

        // Vertical hairline divider
        let vDivider = NSBox()
        vDivider.boxType = .separator
        vDivider.translatesAutoresizingMaskIntoConstraints = false
        content.addSubview(vDivider)

        // 2. Right detail area
        let detail = NSView()
        detail.translatesAutoresizingMaskIntoConstraints = false
        content.addSubview(detail)
        self.detailContainer = detail

        NSLayoutConstraint.activate([
            sidebar.topAnchor.constraint(equalTo: content.topAnchor),
            sidebar.bottomAnchor.constraint(equalTo: content.bottomAnchor),
            sidebar.leadingAnchor.constraint(equalTo: content.leadingAnchor),
            sidebar.widthAnchor.constraint(equalToConstant: 156),

            vDivider.topAnchor.constraint(equalTo: content.topAnchor),
            vDivider.bottomAnchor.constraint(equalTo: content.bottomAnchor),
            vDivider.leadingAnchor.constraint(equalTo: sidebar.trailingAnchor),
            vDivider.widthAnchor.constraint(equalToConstant: 1),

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
                v.topAnchor.constraint(equalTo: detail.topAnchor, constant: 18),
                v.leadingAnchor.constraint(equalTo: detail.leadingAnchor, constant: 18),
                v.trailingAnchor.constraint(equalTo: detail.trailingAnchor, constant: -18),
            ]
            if idx == 1 || idx == 2 {
                // Table pages fill cleanly down to the bottom margin with zero dead gap
                constraints.append(v.bottomAnchor.constraint(equalTo: detail.bottomAnchor, constant: -16))
            }
            NSLayoutConstraint.activate(constraints)
        }
        selectTab(0)
    }

    private func buildSidebarContent(in sidebar: NSView) {
        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 4
        stack.translatesAutoresizingMaskIntoConstraints = false
        sidebar.addSubview(stack)

        // Brand card at top of sidebar (below traffic lights)
        let brandRow = NSStackView()
        brandRow.orientation = .horizontal
        brandRow.alignment = .centerY
        brandRow.spacing = 10
        brandRow.translatesAutoresizingMaskIntoConstraints = false

        let iconView = NSImageView()
        iconView.image = NSApp.applicationIconImage
        iconView.translatesAutoresizingMaskIntoConstraints = false
        iconView.widthAnchor.constraint(equalToConstant: 36).isActive = true
        iconView.heightAnchor.constraint(equalToConstant: 36).isActive = true

        let brandText = NSStackView()
        brandText.orientation = .vertical
        brandText.alignment = .leading
        brandText.spacing = 1
        let nameLbl = NSTextField(labelWithString: "EV")
        nameLbl.font = NSFont.systemFont(ofSize: 16, weight: .bold)
        let trusted = AXIsProcessTrusted()
        let statusLbl = NSTextField(labelWithString: trusted ? "● Đang hoạt động" : "● Chờ quyền")
        statusLbl.font = NSFont.systemFont(ofSize: 11, weight: .medium)
        statusLbl.textColor = trusted ? .systemGreen : .systemOrange
        self.statusLabel = statusLbl
        brandText.addArrangedSubview(nameLbl)
        brandText.addArrangedSubview(statusLbl)

        brandRow.addArrangedSubview(iconView)
        brandRow.addArrangedSubview(brandText)
        stack.addArrangedSubview(brandRow)
        stack.setCustomSpacing(18, after: brandRow)

        let navSpecs: [(String, String)] = [
            ("Cơ bản", "slider.horizontal.3"),
            ("Gõ tắt", "text.badge.plus"),
            ("Ứng dụng", "app.badge.checkmark"),
            ("Hệ thống", "gearshape"),
        ]
        sidebarButtons = navSpecs.enumerated().map { idx, spec in
            let btn = SidebarItemButton(
                title: spec.0,
                symbol: spec.1,
                tag: idx,
                target: self,
                action: #selector(sidebarClicked(_:))
            )
            stack.addArrangedSubview(btn)
            btn.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
            return btn
        }

        let footerLbl = NSTextField(labelWithString: "EV v0.9.0 · Offline")
        footerLbl.font = NSFont.systemFont(ofSize: 10.5)
        footerLbl.textColor = .tertiaryLabelColor
        footerLbl.translatesAutoresizingMaskIntoConstraints = false
        sidebar.addSubview(footerLbl)

        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: sidebar.topAnchor, constant: 38),
            stack.leadingAnchor.constraint(equalTo: sidebar.leadingAnchor, constant: 10),
            stack.trailingAnchor.constraint(equalTo: sidebar.trailingAnchor, constant: -10),

            footerLbl.bottomAnchor.constraint(equalTo: sidebar.bottomAnchor, constant: -12),
            footerLbl.leadingAnchor.constraint(equalTo: sidebar.leadingAnchor, constant: 14),
        ])
    }

    // MARK: - Reusable Apple Settings Components

    private func makePageHeader(title: String, subtitle: String) -> NSView {
        let s = NSStackView()
        s.orientation = .vertical
        s.alignment = .leading
        s.spacing = 1
        let t = NSTextField(labelWithString: title)
        t.font = NSFont.systemFont(ofSize: 17, weight: .bold)
        let sub = NSTextField(labelWithString: subtitle)
        sub.font = NSFont.systemFont(ofSize: 11.5)
        sub.textColor = .secondaryLabelColor
        s.addArrangedSubview(t)
        s.addArrangedSubview(sub)
        return s
    }

    private func makeCard(rows: [NSView]) -> NSView {
        let card = NSView()
        card.wantsLayer = true
        card.layer?.cornerRadius = 10
        card.layer?.borderWidth = 1
        card.layer?.borderColor = NSColor.separatorColor.cgColor
        card.layer?.backgroundColor = NSColor.controlBackgroundColor.cgColor
        card.translatesAutoresizingMaskIntoConstraints = false

        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 0
        stack.translatesAutoresizingMaskIntoConstraints = false
        card.addSubview(stack)

        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: card.topAnchor, constant: 2),
            stack.bottomAnchor.constraint(equalTo: card.bottomAnchor, constant: -2),
            stack.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 12),
            stack.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -12),
        ])

        for (i, row) in rows.enumerated() {
            stack.addArrangedSubview(row)
            row.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
            if i < rows.count - 1 {
                let div = NSBox()
                div.boxType = .separator
                div.translatesAutoresizingMaskIntoConstraints = false
                stack.addArrangedSubview(div)
                div.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
            }
        }
        return card
    }

    private func makeRow(title: String, subtitle: String? = nil, control: NSView) -> NSView {
        let container = NSView()
        container.translatesAutoresizingMaskIntoConstraints = false
        let minH: CGFloat = subtitle == nil ? 34 : 42
        container.heightAnchor.constraint(greaterThanOrEqualToConstant: minH).isActive = true

        let textStack = NSStackView()
        textStack.orientation = .vertical
        textStack.alignment = .leading
        textStack.spacing = 1
        textStack.translatesAutoresizingMaskIntoConstraints = false

        let t = NSTextField(labelWithString: title)
        t.font = NSFont.systemFont(ofSize: 13, weight: .medium)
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
            textStack.leadingAnchor.constraint(equalTo: container.leadingAnchor),
            textStack.centerYAnchor.constraint(equalTo: container.centerYAnchor),
            textStack.trailingAnchor.constraint(lessThanOrEqualTo: control.leadingAnchor, constant: -12),
            control.trailingAnchor.constraint(equalTo: container.trailingAnchor),
            control.centerYAnchor.constraint(equalTo: container.centerYAnchor),
        ])
        return container
    }

    private func wrapTable(_ table: NSTableView, minHeight: CGFloat) -> NSView {
        let holder = NSView()
        holder.wantsLayer = true
        holder.layer?.cornerRadius = 10
        holder.layer?.borderWidth = 1
        holder.layer?.borderColor = NSColor.separatorColor.cgColor
        holder.layer?.masksToBounds = true
        holder.translatesAutoresizingMaskIntoConstraints = false
        holder.heightAnchor.constraint(greaterThanOrEqualToConstant: minHeight).isActive = true
        holder.setContentHuggingPriority(.defaultLow, for: .vertical)

        let scroll = NSScrollView()
        scroll.borderType = .noBorder
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = true
        scroll.backgroundColor = .controlBackgroundColor
        scroll.documentView = table
        scroll.translatesAutoresizingMaskIntoConstraints = false
        holder.addSubview(scroll)

        NSLayoutConstraint.activate([
            scroll.topAnchor.constraint(equalTo: holder.topAnchor),
            scroll.bottomAnchor.constraint(equalTo: holder.bottomAnchor),
            scroll.leadingAnchor.constraint(equalTo: holder.leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: holder.trailingAnchor),
        ])
        return holder
    }

    // MARK: - Pages

    private func buildGeneralPage() -> NSView {
        let page = NSStackView()
        page.orientation = .vertical
        page.alignment = .leading
        page.spacing = 10

        page.addArrangedSubview(makePageHeader(title: "Cơ bản", subtitle: "Kiểu gõ, phím tắt chuyển đổi và quy tắc bỏ dấu tiếng Việt."))

        let enSw = NSSwitch(); enSw.state = state.enabled ? .on : .off; enSw.target = self; enSw.action = #selector(generalChanged)
        self.enabledSwitch = enSw

        let mPop = NSPopUpButton(frame: .zero, pullsDown: false)
        mPop.addItems(withTitles: ["Telex (mở rộng)", "VNI", "VIQR"])
        mPop.selectItem(at: Int(min(state.method, 2)))
        mPop.target = self; mPop.action = #selector(generalChanged)
        mPop.widthAnchor.constraint(equalToConstant: 170).isActive = true
        self.methodPopUp = mPop

        let hkPop = NSPopUpButton(frame: .zero, pullsDown: false)
        let hotkeys = ["opt+z", "ctrl+shift", "ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
        hkPop.addItems(withTitles: ["Option + Z", "Control + Shift", "Control + Option + E", "Control + Shift + E", "Command + Shift + E"])
        if let idx = hotkeys.firstIndex(of: state.toggleHotkey) { hkPop.selectItem(at: idx) }
        hkPop.target = self; hkPop.action = #selector(generalChanged)
        hkPop.widthAnchor.constraint(equalToConstant: 170).isActive = true
        self.hotkeyPopUp = hkPop

        let card1 = makeCard(rows: [
            makeRow(title: "Bật gõ tiếng Việt", subtitle: "Tắt để chuyển nhanh sang tiếng Anh", control: enSw),
            makeRow(title: "Kiểu gõ", subtitle: "Hỗ trợ w/]/[ → ư/ơ và hoàn tác đúp phím", control: mPop),
            makeRow(title: "Phím tắt chuyển V ↔ E", control: hkPop),
        ])
        page.addArrangedSubview(card1)
        card1.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let toneSw = NSSwitch(); toneSw.state = state.modernTone ? .on : .off; toneSw.target = self; toneSw.action = #selector(generalChanged)
        self.modernToneSwitch = toneSw

        let srSw = NSSwitch(); srSw.state = state.smartRestore ? .on : .off; srSw.target = self; srSw.action = #selector(generalChanged)
        self.smartRestoreSwitch = srSw

        let acSw = NSSwitch(); acSw.state = state.autoCorrect ? .on : .off; acSw.target = self; acSw.action = #selector(generalChanged)
        self.autoCorrectSwitch = acSw

        let card2 = makeCard(rows: [
            makeRow(title: "Đặt dấu kiểu mới", subtitle: "Bật: hoà, khoẻ, thuý · Tắt: hòa, khỏe, thúy", control: toneSw),
            makeRow(title: "Smart Restore thông minh", subtitle: "Tự giữ nguyên từ tiếng Anh, code, URL", control: srSw),
            makeRow(title: "Tự động sửa lỗi chính tả", subtitle: "Tự sửa đảo phím (địhn→định), lặp chữ, g/gh", control: acSw),
        ])
        page.addArrangedSubview(card2)
        card2.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true
        return page
    }

    private func buildMacrosPage() -> NSView {
        let page = NSStackView()
        page.orientation = .vertical
        page.alignment = .leading
        page.spacing = 10

        page.addArrangedSubview(makePageHeader(title: "Gõ tắt", subtitle: "Tự động mở rộng từ viết tắt khi bấm phím Space."))

        let mSw = NSSwitch(); mSw.state = state.macroEnabled ? .on : .off; mSw.target = self; mSw.action = #selector(generalChanged)
        self.macroEnabledSwitch = mSw
        let card = makeCard(rows: [makeRow(title: "Bật tính năng gõ tắt (Macro)", control: mSw)])
        page.addArrangedSubview(card)
        card.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let kField = NSTextField(string: ""); kField.placeholderString = "Từ tắt (vd: vn)"; kField.widthAnchor.constraint(equalToConstant: 110).isActive = true
        let vField = NSTextField(string: ""); vField.placeholderString = "Nội dung thay thế (vd: Việt Nam)"
        let addBtn = NSButton(title: "Thêm", target: self, action: #selector(addMacroClicked)); addBtn.bezelStyle = .rounded
        let delBtn = NSButton(title: "Xóa", target: self, action: #selector(removeMacroClicked)); delBtn.bezelStyle = .rounded
        self.macroKeyField = kField; self.macroValField = vField

        let inputRow = NSStackView(views: [kField, vField, addBtn, delBtn])
        inputRow.orientation = .horizontal; inputRow.spacing = 8
        page.addArrangedSubview(inputRow)
        inputRow.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let table = NSTableView()
        let c1 = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("k")); c1.title = "Từ viết tắt"; c1.width = 110
        let c2 = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("v")); c2.title = "Nội dung thay thế"; c2.width = 285
        table.addTableColumn(c1); table.addTableColumn(c2)
        table.columnAutoresizingStyle = .lastColumnOnlyAutoresizingStyle
        table.usesAlternatingRowBackgroundColors = true
        table.rowHeight = 24
        table.dataSource = self; table.delegate = self
        self.macroTable = table

        let tblWrap = wrapTable(table, minHeight: 160)
        page.addArrangedSubview(tblWrap)
        tblWrap.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true
        return page
    }

    private func buildAppsPage() -> NSView {
        let page = NSStackView()
        page.orientation = .vertical
        page.alignment = .leading
        page.spacing = 10

        page.addArrangedSubview(makePageHeader(title: "Ứng dụng & Tương thích", subtitle: "Bảo vệ mật khẩu, Remote Desktop và danh sách loại trừ."))

        let ok1 = NSTextField(labelWithString: "Luôn bật"); ok1.textColor = .systemGreen; ok1.font = NSFont.systemFont(ofSize: 12, weight: .semibold)
        let remotePop = NSPopUpButton(frame: .zero, pullsDown: false)
        remotePop.addItems(withTitles: [
            "Tự nhường máy kia (PassThrough)",
            "Gõ tại máy này (SafeCommit)",
        ])
        remotePop.selectItem(at: Int(min(state.remoteMode, 1)))
        remotePop.target = self; remotePop.action = #selector(generalChanged)
        remotePop.widthAnchor.constraint(equalToConstant: 215).isActive = true
        self.remoteModePopUp = remotePop
        let card = makeCard(rows: [
            makeRow(title: "Bảo vệ ô mật khẩu", subtitle: "Tự PassThrough khi bật Secure Event Input", control: ok1),
            makeRow(title: "Điều khiển từ xa (Remote / VM)", subtitle: "Chống đụng 2 bộ gõ trên RDP, RustDesk, VNC", control: remotePop),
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
        let addBtn = NSButton(title: "Loại trừ", target: self, action: #selector(addBypassApp)); addBtn.bezelStyle = .rounded
        let delBtn = NSButton(title: "Xóa", target: self, action: #selector(removeBypassApp)); delBtn.bezelStyle = .rounded
        let pickRow = NSStackView(views: [appPop, addBtn, delBtn])
        pickRow.orientation = .horizontal; pickRow.spacing = 8
        page.addArrangedSubview(pickRow)
        pickRow.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let table = NSTableView()
        let col = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("app")); col.title = "Ứng dụng tự chuyển sang Tiếng Anh (Bypass)"; col.width = 395
        table.addTableColumn(col)
        table.columnAutoresizingStyle = .lastColumnOnlyAutoresizingStyle
        table.usesAlternatingRowBackgroundColors = true
        table.rowHeight = 24
        table.dataSource = self; table.delegate = self
        self.bypassTable = table

        let tblWrap = wrapTable(table, minHeight: 120)
        page.addArrangedSubview(tblWrap)
        tblWrap.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true
        return page
    }

    private func buildSystemPage() -> NSView {
        let page = NSStackView()
        page.orientation = .vertical
        page.alignment = .leading
        page.spacing = 10

        page.addArrangedSubview(makePageHeader(title: "Hệ thống & Công cụ", subtitle: "Khởi động cùng macOS, kiểu biểu tượng và chuyển mã."))

        let loginSw = NSSwitch(); loginSw.state = state.launchAtLogin ? .on : .off; loginSw.target = self; loginSw.action = #selector(generalChanged)
        self.launchAtLoginSwitch = loginSw

        let badgePop = NSPopUpButton(frame: .zero, pullsDown: false)
        badgePop.addItems(withTitles: ["Chữ V / E tối giản", "Biểu tượng màu V / E"])
        badgePop.selectItem(at: Int(min(state.badgeStyle, 1)))
        badgePop.target = self; badgePop.action = #selector(generalChanged)
        badgePop.widthAnchor.constraint(equalToConstant: 185).isActive = true
        self.badgeStylePopUp = badgePop

        let axBtn = NSButton(title: "Mở Accessibility…", target: self, action: #selector(openAccessibility)); axBtn.bezelStyle = .rounded
        let diagBtn = NSButton(title: "Xuất Desktop…", target: self, action: #selector(exportDiagClicked)); diagBtn.bezelStyle = .rounded
        let autoUpdSw = NSSwitch(); autoUpdSw.state = state.autoUpdate ? .on : .off; autoUpdSw.target = self; autoUpdSw.action = #selector(generalChanged)
        self.autoUpdateSwitch = autoUpdSw
        let updBtn = NSButton(title: "Kiểm tra ngay", target: self, action: #selector(checkUpdatesClicked)); updBtn.bezelStyle = .rounded
        let updCtrl = NSStackView(views: [autoUpdSw, updBtn]); updCtrl.orientation = .horizontal; updCtrl.spacing = 8

        let card1 = makeCard(rows: [
            makeRow(title: "Tự khởi động cùng hệ thống", subtitle: "Tự mở nền khi đăng nhập macOS", control: loginSw),
            makeRow(title: "Biểu tượng thanh menu", control: badgePop),
            makeRow(title: "Quyền Trợ năng (Accessibility)", control: axBtn),
            makeRow(title: "Log chẩn đoán ẩn danh", subtitle: "Ẩn ký tự hoàn toàn, không gửi mạng", control: diagBtn),
            makeRow(title: "Tự động cập nhật (Auto-Update)", subtitle: "Kiểm tra bản mới từ GitHub Releases", control: updCtrl),
        ])
        page.addArrangedSubview(card1)
        card1.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let b1 = NSButton(title: "Uni → TCVN3", target: self, action: #selector(convUniToTcvn3)); b1.bezelStyle = .rounded
        let b2 = NSButton(title: "TCVN3 → Uni", target: self, action: #selector(convTcvn3ToUni)); b2.bezelStyle = .rounded
        let b3 = NSButton(title: "Uni → VNI", target: self, action: #selector(convUniToVni)); b3.bezelStyle = .rounded
        let convStack = NSStackView(views: [b1, b2, b3]); convStack.orientation = .horizontal; convStack.spacing = 6
        let card2 = makeCard(rows: [makeRow(title: "Chuyển mã Clipboard", control: convStack)])
        page.addArrangedSubview(card2)
        card2.widthAnchor.constraint(equalTo: page.widthAnchor).isActive = true

        let toast = NSTextField(labelWithString: "")
        toast.font = NSFont.systemFont(ofSize: 11.5, weight: .medium)
        toast.textColor = .systemGreen
        self.toastLabel = toast
        page.addArrangedSubview(toast)
        return page
    }

    // MARK: - Actions

    private func selectTab(_ index: Int) {
        for (i, btn) in sidebarButtons.enumerated() {
            btn.isSelectedItem = (i == index)
        }
        for (i, v) in tabViews.enumerated() {
            v.isHidden = (i != index)
        }
    }

    @objc private func sidebarClicked(_ sender: NSButton) {
        selectTab(sender.tag)
    }

    @objc private func generalChanged() {
        let hotkeys = ["opt+z", "ctrl+shift", "ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
        state.enabled = (enabledSwitch?.state == .on)
        state.method = UInt8(max(0, methodPopUp?.indexOfSelectedItem ?? 0))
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
        onApply?(state)
    }

    @objc private func removeMacroClicked() {
        guard let row = macroTable?.selectedRow, row >= 0, row < sortedMacroKeys.count else { return }
        state.macros.removeValue(forKey: sortedMacroKeys[row])
        sortedMacroKeys = state.macros.keys.sorted()
        macroTable?.reloadData()
        onApply?(state)
    }

    @objc private func addBypassApp() {
        guard let idx = runningAppsPopUp?.indexOfSelectedItem, idx >= 0, idx < runningBundleIds.count else { return }
        let bid = runningBundleIds[idx]
        if !state.bypassApps.contains(bid) {
            state.bypassApps.append(bid)
            bypassTable?.reloadData()
            onApply?(state)
        }
    }

    @objc private func removeBypassApp() {
        guard let row = bypassTable?.selectedRow, row >= 0, row < state.bypassApps.count else { return }
        state.bypassApps.remove(at: row)
        bypassTable?.reloadData()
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
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.0) { [weak self] in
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
