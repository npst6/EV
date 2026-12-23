import ApplicationServices
import Cocoa

struct EVPrefsState {
    var enabled: Bool
    var launchAtLogin: Bool
    var method: UInt8
    var modernTone: Bool
    var smartRestore: Bool
    var macroEnabled: Bool
    var badgeStyle: UInt8 // 0 = Minimal V/E glyph, 1 = EVKey crimson badge
    var toggleHotkey: String
    var macros: [String: String]
    var bypassApps: [String]
}

/// Rich 4-tab Apple macOS System Settings window with EVKey/OpenKey feature parity.
final class EVPreferencesWindowController: NSWindowController, NSTableViewDataSource, NSTableViewDelegate {
    private var state: EVPrefsState
    private var onApply: ((EVPrefsState) -> Void)?
    private var onExportDiag: (() -> Void)?
    private var onConvertClipboard: ((UInt8) -> Void)?

    private var segControl: NSSegmentedControl?
    private var tabView: NSTabView?
    private var enabledSwitch: NSSwitch?
    private var methodPopUp: NSPopUpButton?
    private var hotkeyPopUp: NSPopUpButton?
    private var modernToneSwitch: NSSwitch?
    private var smartRestoreSwitch: NSSwitch?
    private var macroEnabledSwitch: NSSwitch?
    private var launchAtLoginSwitch: NSSwitch?
    private var badgeStylePopUp: NSPopUpButton?

    private var macroKeyField: NSTextField?
    private var macroValField: NSTextField?
    private var macroTable: NSTableView?
    private var sortedMacroKeys: [String] = []

    private var runningAppsPopUp: NSPopUpButton?
    private var runningBundleIds: [String] = []
    private var bypassTable: NSTableView?
    private var statusBanner: NSTextField?

    init(
        state: EVPrefsState,
        onApply: @escaping (EVPrefsState) -> Void,
        onExportDiag: @escaping () -> Void = {},
        onConvertClipboard: @escaping (UInt8) -> Void = { _ in }
    ) {
        self.state = state
        self.onApply = onApply
        self.onExportDiag = onExportDiag
        self.onConvertClipboard = onConvertClipboard
        self.sortedMacroKeys = state.macros.keys.sorted()

        let win = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 540, height: 500),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        win.title = "EV — Cài đặt bộ gõ tiếng Việt"
        win.backgroundColor = .windowBackgroundColor
        win.center()
        win.level = .floating
        super.init(window: win)
        buildUI()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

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

    private func makeRow(icon: String, title: String, subtitle: String? = nil, control: NSView) -> NSStackView {
        let img = NSImageView()
        if let sym = NSImage(systemSymbolName: icon, accessibilityDescription: nil) {
            let cfg = NSImage.SymbolConfiguration(pointSize: 15, weight: .medium)
            img.image = sym.withSymbolConfiguration(cfg)
            img.contentTintColor = .controlAccentColor
        }
        img.translatesAutoresizingMaskIntoConstraints = false
        img.widthAnchor.constraint(equalToConstant: 22).isActive = true

        let textStack = NSStackView()
        textStack.orientation = .vertical
        textStack.alignment = .leading
        textStack.spacing = 1
        let titleLbl = NSTextField(labelWithString: title)
        titleLbl.font = NSFont.systemFont(ofSize: 13, weight: .medium)
        textStack.addArrangedSubview(titleLbl)
        if let sub = subtitle {
            let subLbl = NSTextField(labelWithString: sub)
            subLbl.font = NSFont.systemFont(ofSize: 11)
            subLbl.textColor = .secondaryLabelColor
            textStack.addArrangedSubview(subLbl)
        }

        let spacer = NSView()
        spacer.setContentHuggingPriority(.defaultLow, for: .horizontal)

        let row = NSStackView(views: [img, textStack, spacer, control])
        row.orientation = .horizontal
        row.alignment = .centerY
        row.spacing = 10
        row.translatesAutoresizingMaskIntoConstraints = false
        return row
    }

    private func makeDivider() -> NSBox {
        let d = NSBox()
        d.boxType = .separator
        d.translatesAutoresizingMaskIntoConstraints = false
        return d
    }

    private func buildUI() {
        guard let content = window?.contentView else { return }

        // Top Apple-style header + segmented tab bar
        let header = NSStackView()
        header.orientation = .horizontal
        header.alignment = .centerY
        header.spacing = 12
        header.translatesAutoresizingMaskIntoConstraints = false

        let appIcon = NSImageView()
        appIcon.image = NSApp.applicationIconImage
        appIcon.translatesAutoresizingMaskIntoConstraints = false
        appIcon.widthAnchor.constraint(equalToConstant: 36).isActive = true
        appIcon.heightAnchor.constraint(equalToConstant: 36).isActive = true

        let titleStack = NSStackView()
        titleStack.orientation = .vertical
        titleStack.alignment = .leading
        titleStack.spacing = 1
        let hTitle = NSTextField(labelWithString: "EV — Bộ gõ tiếng Việt (Rust)")
        hTitle.font = NSFont.systemFont(ofSize: 15, weight: .bold)
        let trusted = AXIsProcessTrusted()
        let hSub = NSTextField(labelWithString: trusted
            ? "● Đang hoạt động · 100% Offline · v0.6.0"
            : "⚠ Chưa có quyền Trợ năng (Accessibility) · v0.6.0")
        hSub.font = NSFont.systemFont(ofSize: 11.5)
        hSub.textColor = trusted ? .systemGreen : .systemOrange
        self.statusBanner = hSub
        titleStack.addArrangedSubview(hTitle)
        titleStack.addArrangedSubview(hSub)

        header.addArrangedSubview(appIcon)
        header.addArrangedSubview(titleStack)

        let seg = NSSegmentedControl(
            labels: ["Cơ bản", "Gõ tắt", "Ứng dụng", "Hệ thống"],
            trackingMode: .selectOne,
            target: self,
            action: #selector(tabChanged)
        )
        seg.segmentStyle = .rounded
        seg.selectedSegment = 0
        seg.translatesAutoresizingMaskIntoConstraints = false
        self.segControl = seg

        let tv = NSTabView()
        tv.tabViewType = .noTabsNoBorder
        tv.translatesAutoresizingMaskIntoConstraints = false
        self.tabView = tv

        let t1 = NSTabViewItem(identifier: "general"); t1.view = buildGeneralTab(); tv.addTabViewItem(t1)
        let t2 = NSTabViewItem(identifier: "macros"); t2.view = buildMacrosTab(); tv.addTabViewItem(t2)
        let t3 = NSTabViewItem(identifier: "apps"); t3.view = buildAppsTab(); tv.addTabViewItem(t3)
        let t4 = NSTabViewItem(identifier: "system"); t4.view = buildSystemTab(); tv.addTabViewItem(t4)

        let root = NSStackView(views: [header, seg, tv])
        root.orientation = .vertical
        root.alignment = .leading
        root.spacing = 14
        root.edgeInsets = NSEdgeInsets(top: 16, left: 20, bottom: 16, right: 20)
        root.translatesAutoresizingMaskIntoConstraints = false
        content.addSubview(root)

        NSLayoutConstraint.activate([
            root.topAnchor.constraint(equalTo: content.topAnchor),
            root.bottomAnchor.constraint(equalTo: content.bottomAnchor),
            root.leadingAnchor.constraint(equalTo: content.leadingAnchor),
            root.trailingAnchor.constraint(equalTo: content.trailingAnchor),
            seg.widthAnchor.constraint(equalTo: root.widthAnchor, constant: -40),
            tv.widthAnchor.constraint(equalTo: root.widthAnchor, constant: -40),
        ])
    }

    private func buildGeneralTab() -> NSView {
        let card = makeCard()
        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 10
        stack.translatesAutoresizingMaskIntoConstraints = false

        let enSw = NSSwitch(); enSw.state = state.enabled ? .on : .off; enSw.target = self; enSw.action = #selector(generalChanged)
        self.enabledSwitch = enSw

        let mPop = NSPopUpButton(frame: .zero, pullsDown: false)
        mPop.addItems(withTitles: ["Telex (mở rộng)", "VNI", "VIQR"])
        mPop.selectItem(at: Int(min(state.method, 2)))
        mPop.target = self; mPop.action = #selector(generalChanged)
        mPop.widthAnchor.constraint(equalToConstant: 175).isActive = true
        self.methodPopUp = mPop

        let hkPop = NSPopUpButton(frame: .zero, pullsDown: false)
        let hotkeys = ["opt+z", "ctrl+shift", "ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
        hkPop.addItems(withTitles: ["Option + Z (mặc định)", "Control + Shift", "Control + Option + E", "Control + Shift + E", "Command + Shift + E"])
        if let idx = hotkeys.firstIndex(of: state.toggleHotkey) { hkPop.selectItem(at: idx) }
        hkPop.target = self; hkPop.action = #selector(generalChanged)
        hkPop.widthAnchor.constraint(equalToConstant: 175).isActive = true
        self.hotkeyPopUp = hkPop

        let toneSw = NSSwitch(); toneSw.state = state.modernTone ? .on : .off; toneSw.target = self; toneSw.action = #selector(generalChanged)
        self.modernToneSwitch = toneSw

        let srSw = NSSwitch(); srSw.state = state.smartRestore ? .on : .off; srSw.target = self; srSw.action = #selector(generalChanged)
        self.smartRestoreSwitch = srSw

        let items: [NSView] = [
            makeRow(icon: "character.textbox", title: "Bật gõ tiếng Việt", subtitle: "Tắt để gõ tiếng Anh thuần túy", control: enSw),
            makeDivider(),
            makeRow(icon: "keyboard", title: "Kiểu gõ", subtitle: "Hỗ trợ w/]/[ → ư/ơ và hoàn tác đúp phím", control: mPop),
            makeDivider(),
            makeRow(icon: "command", title: "Phím tắt chuyển V ↔ E", subtitle: "Chuyển nhanh không cần bấm chuột", control: hkPop),
            makeDivider(),
            makeRow(icon: "textformat.abc.dottedunderline", title: "Đặt dấu kiểu mới", subtitle: "Bật: hoà, khoẻ, thuý · Tắt: hòa, khỏe, thúy", control: toneSw),
            makeDivider(),
            makeRow(icon: "wand.and.stars", title: "Smart Restore thông minh", subtitle: "Tự giữ nguyên từ tiếng Anh, code, URL (antigravity, struct…)", control: srSw),
        ]
        for v in items {
            stack.addArrangedSubview(v)
            v.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        card.contentView = stack
        return card
    }

    private func buildMacrosTab() -> NSView {
        let wrap = NSStackView()
        wrap.orientation = .vertical
        wrap.alignment = .leading
        wrap.spacing = 10

        let topCard = makeCard()
        let mSw = NSSwitch(); mSw.state = state.macroEnabled ? .on : .off; mSw.target = self; mSw.action = #selector(generalChanged)
        self.macroEnabledSwitch = mSw
        let topRow = makeRow(icon: "text.badge.plus", title: "Cho phép gõ tắt (Macro)", subtitle: "Tự mở rộng khi bấm phím Space", control: mSw)
        topCard.contentView = topRow
        wrap.addArrangedSubview(topCard)
        topCard.widthAnchor.constraint(equalTo: wrap.widthAnchor).isActive = true

        // Add row
        let kField = NSTextField(string: ""); kField.placeholderString = "Từ tắt (vd: vn)"; kField.widthAnchor.constraint(equalToConstant: 120).isActive = true
        let vField = NSTextField(string: ""); vField.placeholderString = "Nội dung thay thế (vd: Việt Nam)"
        let addBtn = NSButton(title: "+ Thêm", target: self, action: #selector(addMacroClicked)); addBtn.bezelStyle = .rounded
        let delBtn = NSButton(title: "Xóa chọn", target: self, action: #selector(removeMacroClicked)); delBtn.bezelStyle = .rounded
        self.macroKeyField = kField; self.macroValField = vField

        let inputRow = NSStackView(views: [kField, vField, addBtn, delBtn])
        inputRow.orientation = .horizontal; inputRow.spacing = 8
        wrap.addArrangedSubview(inputRow)
        inputRow.widthAnchor.constraint(equalTo: wrap.widthAnchor).isActive = true

        // TableView
        let scroll = NSScrollView()
        scroll.borderType = .bezelBorder
        scroll.hasVerticalScroller = true
        scroll.heightAnchor.constraint(equalToConstant: 240).isActive = true
        let table = NSTableView()
        let c1 = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("k")); c1.title = "Từ viết tắt"; c1.width = 130
        let c2 = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("v")); c2.title = "Nội dung thay thế"; c2.width = 340
        table.addTableColumn(c1); table.addTableColumn(c2)
        table.usesAlternatingRowBackgroundColors = true
        table.dataSource = self; table.delegate = self
        scroll.documentView = table
        self.macroTable = table
        wrap.addArrangedSubview(scroll)
        scroll.widthAnchor.constraint(equalTo: wrap.widthAnchor).isActive = true
        return wrap
    }

    private func buildAppsTab() -> NSView {
        let wrap = NSStackView()
        wrap.orientation = .vertical
        wrap.alignment = .leading
        wrap.spacing = 10

        let infoCard = makeCard()
        let infoStack = NSStackView()
        infoStack.orientation = .vertical; infoStack.alignment = .leading; infoStack.spacing = 8
        let ok1 = NSTextField(labelWithString: "✓ Luôn bật"); ok1.textColor = .systemGreen; ok1.font = NSFont.systemFont(ofSize: 12, weight: .semibold)
        let ok2 = NSTextField(labelWithString: "✓ Tự động"); ok2.textColor = .systemGreen; ok2.font = NSFont.systemFont(ofSize: 12, weight: .semibold)
        let r1 = makeRow(icon: "lock.shield", title: "Bảo vệ ô mật khẩu (Secure Input)", subtitle: "Tự PassThrough tuyệt đối khi nhập password", control: ok1)
        let r2 = makeRow(icon: "display.2", title: "Chế độ Remote Desktop (SafeCommit)", subtitle: "Tự kích hoạt cho RDP, RustDesk, AnyDesk, TeamViewer, VNC", control: ok2)
        infoStack.addArrangedSubview(r1); r1.widthAnchor.constraint(equalTo: infoStack.widthAnchor).isActive = true
        infoStack.addArrangedSubview(makeDivider())
        infoStack.addArrangedSubview(r2); r2.widthAnchor.constraint(equalTo: infoStack.widthAnchor).isActive = true
        infoCard.contentView = infoStack
        wrap.addArrangedSubview(infoCard)
        infoCard.widthAnchor.constraint(equalTo: wrap.widthAnchor).isActive = true

        // Running apps picker
        let appPop = NSPopUpButton(frame: .zero, pullsDown: false)
        let apps = NSWorkspace.shared.runningApplications
            .filter { $0.activationPolicy == .regular && $0.bundleIdentifier != nil }
            .sorted { ($0.localizedName ?? "") < ($1.localizedName ?? "") }
        runningBundleIds = apps.compactMap { $0.bundleIdentifier }
        for a in apps {
            appPop.addItem(withTitle: "\(a.localizedName ?? "") (\(a.bundleIdentifier ?? ""))")
        }
        self.runningAppsPopUp = appPop
        let addAppBtn = NSButton(title: "+ Loại trừ", target: self, action: #selector(addBypassApp)); addAppBtn.bezelStyle = .rounded
        let delAppBtn = NSButton(title: "Xóa chọn", target: self, action: #selector(removeBypassApp)); delAppBtn.bezelStyle = .rounded

        let pickRow = NSStackView(views: [appPop, addAppBtn, delAppBtn])
        pickRow.orientation = .horizontal; pickRow.spacing = 8
        wrap.addArrangedSubview(pickRow)
        pickRow.widthAnchor.constraint(equalTo: wrap.widthAnchor).isActive = true

        let scroll = NSScrollView()
        scroll.borderType = .bezelBorder
        scroll.hasVerticalScroller = true
        scroll.heightAnchor.constraint(equalToConstant: 165).isActive = true
        let table = NSTableView()
        let col = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("app")); col.title = "Ứng dụng tự chuyển sang Tiếng Anh (Bypass)"; col.width = 460
        table.addTableColumn(col)
        table.usesAlternatingRowBackgroundColors = true
        table.dataSource = self; table.delegate = self
        scroll.documentView = table
        self.bypassTable = table
        wrap.addArrangedSubview(scroll)
        scroll.widthAnchor.constraint(equalTo: wrap.widthAnchor).isActive = true
        return wrap
    }

    private func buildSystemTab() -> NSView {
        let wrap = NSStackView()
        wrap.orientation = .vertical
        wrap.alignment = .leading
        wrap.spacing = 12

        let card = makeCard()
        let stack = NSStackView()
        stack.orientation = .vertical; stack.alignment = .leading; stack.spacing = 10

        let loginSw = NSSwitch(); loginSw.state = state.launchAtLogin ? .on : .off; loginSw.target = self; loginSw.action = #selector(generalChanged)
        self.launchAtLoginSwitch = loginSw

        let badgePop = NSPopUpButton(frame: .zero, pullsDown: false)
        badgePop.addItems(withTitles: ["Chữ V / E tối giản (cùng màu macOS)", "Badge màu đỏ / xám (kiểu EVKey)"])
        badgePop.selectItem(at: Int(min(state.badgeStyle, 1)))
        badgePop.target = self; badgePop.action = #selector(generalChanged)
        badgePop.widthAnchor.constraint(equalToConstant: 230).isActive = true
        self.badgeStylePopUp = badgePop

        let axBtn = NSButton(title: "Mở Accessibility…", target: self, action: #selector(openAccessibility)); axBtn.bezelStyle = .rounded
        let diagBtn = NSButton(title: "Xuất JSON…", target: self, action: #selector(exportDiagClicked)); diagBtn.bezelStyle = .rounded

        let rows: [NSView] = [
            makeRow(icon: "power", title: "Tự khởi động cùng hệ thống", subtitle: "LaunchAgent chạy nền khi mở macOS", control: loginSw),
            makeDivider(),
            makeRow(icon: "menubar.rectangle", title: "Biểu tượng thanh menu", subtitle: "Hiển thị ở góc trên bên phải màn hình", control: badgePop),
            makeDivider(),
            makeRow(icon: "hand.raised", title: "Quyền Trợ năng (Accessibility)", subtitle: "Cần thiết để bắt phím toàn hệ thống", control: axBtn),
            makeDivider(),
            makeRow(icon: "doc.text.magnifyingglass", title: "Xuất log chẩn đoán ẩn danh", subtitle: "RedactedRingBuffer ẩn ký tự, lưu ra Desktop", control: diagBtn),
        ]
        for v in rows {
            stack.addArrangedSubview(v)
            v.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        card.contentView = stack
        wrap.addArrangedSubview(card)
        card.widthAnchor.constraint(equalTo: wrap.widthAnchor).isActive = true

        // Charset converter card
        let convCard = makeCard()
        let b1 = NSButton(title: "Unicode → TCVN3", target: self, action: #selector(convUniToTcvn3)); b1.bezelStyle = .rounded
        let b2 = NSButton(title: "TCVN3 → Unicode", target: self, action: #selector(convTcvn3ToUni)); b2.bezelStyle = .rounded
        let b3 = NSButton(title: "Unicode → VNI Win", target: self, action: #selector(convUniToVni)); b3.bezelStyle = .rounded
        let convStack = NSStackView(views: [b1, b2, b3])
        convStack.orientation = .horizontal; convStack.spacing = 8
        let convRow = makeRow(icon: "arrow.left.arrow.right", title: "Chuyển mã Clipboard", subtitle: "Đổi mã văn bản đang copy", control: convStack)
        convCard.contentView = convRow
        wrap.addArrangedSubview(convCard)
        convCard.widthAnchor.constraint(equalTo: wrap.widthAnchor).isActive = true

        return wrap
    }

    @objc private func tabChanged() {
        if let idx = segControl?.selectedSegment {
            tabView?.selectTabViewItem(at: idx)
        }
    }

    @objc private func generalChanged() {
        let hotkeys = ["opt+z", "ctrl+shift", "ctrl+opt+e", "ctrl+shift+e", "cmd+shift+e"]
        state.enabled = (enabledSwitch?.state == .on)
        state.method = UInt8(max(0, methodPopUp?.indexOfSelectedItem ?? 0))
        state.modernTone = (modernToneSwitch?.state == .on)
        state.smartRestore = (smartRestoreSwitch?.state == .on)
        state.macroEnabled = (macroEnabledSwitch?.state == .on)
        state.launchAtLogin = (launchAtLoginSwitch?.state == .on)
        state.badgeStyle = UInt8(max(0, badgeStylePopUp?.indexOfSelectedItem ?? 0))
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
        let k = sortedMacroKeys[row]
        state.macros.removeValue(forKey: k)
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

    @objc private func exportDiagClicked() { onExportDiag?() }
    @objc private func convUniToTcvn3() { onConvertClipboard?(0) }
    @objc private func convTcvn3ToUni() { onConvertClipboard?(1) }
    @objc private func convUniToVni() { onConvertClipboard?(2) }

    // NSTableViewDataSource & Delegate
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
