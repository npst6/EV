// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import ApplicationServices
import Carbon
import Cocoa

private let EV_SYNTHETIC_TAG: Int64 = 0x4556_5253 // "EVRS"

private struct EVMenuConfig: Codable {
    var method: UInt8 = 0 // 0=Telex, 1=VNI, 2=VIQR
    var modernTone: UInt8 = 1
    var vietnameseEnabled: Bool = true
    var smartRestore: Bool = true
    var autoCorrect: Bool = true
    var macroEnabled: Bool = true
    var badgeStyle: UInt8 = 0 // 0=Minimal monochrome V/E, 1=Colored badge
    var remoteMode: UInt8 = 0 // 0=PassThroughToRemote (default), 1=LocalSafeCommit
    var remotePasteStyle: UInt8 = 0 // 0=Ctrl+V (Windows), 1=Ctrl+Shift+V (Linux/Terminal), 2=Cmd+V (macOS)
    var remoteModeByHost: [String: UInt8] = [:]
    var knownRemoteHosts: [String] = []
    var autoUpdate: Bool = true
    var toggleHotkey: String = "opt+z"
    var uiLanguage: String = "auto" // "auto" | "vi" | "en"
    var appearanceMode: UInt8 = 0 // 0=System, 1=Light, 2=Dark
    var macros: [String: String] = [:]
    var bypassApps: [String] = []
    var appInputStates: [String: Bool] = [:]

    enum CodingKeys: String, CodingKey {
        case method, modernTone, vietnameseEnabled, smartRestore, autoCorrect, macroEnabled
        case badgeStyle, remoteMode, remotePasteStyle, remoteModeByHost, knownRemoteHosts, autoUpdate, toggleHotkey, uiLanguage, appearanceMode
        case macros, bypassApps, appInputStates
    }

    init() {}

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        method = try c.decodeIfPresent(UInt8.self, forKey: .method) ?? 0
        modernTone = try c.decodeIfPresent(UInt8.self, forKey: .modernTone) ?? 1
        vietnameseEnabled = try c.decodeIfPresent(Bool.self, forKey: .vietnameseEnabled) ?? true
        smartRestore = try c.decodeIfPresent(Bool.self, forKey: .smartRestore) ?? true
        autoCorrect = try c.decodeIfPresent(Bool.self, forKey: .autoCorrect) ?? true
        macroEnabled = try c.decodeIfPresent(Bool.self, forKey: .macroEnabled) ?? true
        badgeStyle = try c.decodeIfPresent(UInt8.self, forKey: .badgeStyle) ?? 0
        remoteMode = try c.decodeIfPresent(UInt8.self, forKey: .remoteMode) ?? 0
        remotePasteStyle = try c.decodeIfPresent(UInt8.self, forKey: .remotePasteStyle) ?? 0
        remoteModeByHost = try c.decodeIfPresent([String: UInt8].self, forKey: .remoteModeByHost) ?? [:]
        knownRemoteHosts = try c.decodeIfPresent([String].self, forKey: .knownRemoteHosts) ?? []
        autoUpdate = try c.decodeIfPresent(Bool.self, forKey: .autoUpdate) ?? true
        toggleHotkey = try c.decodeIfPresent(String.self, forKey: .toggleHotkey) ?? "opt+z"
        uiLanguage = try c.decodeIfPresent(String.self, forKey: .uiLanguage) ?? "auto"
        appearanceMode = try c.decodeIfPresent(UInt8.self, forKey: .appearanceMode) ?? 0
        macros = try c.decodeIfPresent([String: String].self, forKey: .macros) ?? [:]
        bypassApps = try c.decodeIfPresent([String].self, forKey: .bypassApps) ?? []
        appInputStates = try c.decodeIfPresent([String: Bool].self, forKey: .appInputStates) ?? [:]
    }

    static var fileURL: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Application Support")
        return base.appendingPathComponent("EV", isDirectory: true).appendingPathComponent("config.json")
    }

    static var backupFileURL: URL {
        fileURL.deletingLastPathComponent().appendingPathComponent("config.json.bak")
    }

    static func load() -> EVMenuConfig {
        if let data = try? Data(contentsOf: fileURL),
           !data.isEmpty,
           let decoded = try? JSONDecoder().decode(EVMenuConfig.self, from: data) {
            return decoded
        }
        // Auto-recover from config.json.bak if primary config.json was corrupted / 0-byte on power loss
        if let bakData = try? Data(contentsOf: backupFileURL),
           !bakData.isEmpty,
           let recovered = try? JSONDecoder().decode(EVMenuConfig.self, from: bakData) {
            return recovered
        }
        return EVMenuConfig()
    }

    private static let ioQueue = DispatchQueue(label: "io.github.npst6.ev.config-io", qos: .utility)

    func save() {
        let snapshot = self
        Self.ioQueue.async {
            let fm = FileManager.default
            let dir = Self.fileURL.deletingLastPathComponent()
            try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
            if let data = try? JSONEncoder().encode(snapshot), !data.isEmpty {
                // Keep a rolling 0600 backup of the previous valid config before atomic overwrite
                if let prev = try? Data(contentsOf: Self.fileURL), !prev.isEmpty {
                    try? prev.write(to: Self.backupFileURL, options: .atomic)
                    try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: Self.backupFileURL.path)
                }
                try? data.write(to: Self.fileURL, options: .atomic)
                // Enforce owner-only 0600 permissions for local privacy (macros & app list)
                try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: Self.fileURL.path)
            }
        }
    }
}

final class EVMenuBarAppDelegate: NSObject, NSApplicationDelegate {
    private var statusItem: NSStatusItem?
    private var handle: OpaquePointer?
    private var config: EVMenuConfig = EVMenuConfig.load()
    private var eventTap: CFMachPort?
    private var runLoopSource: CFRunLoopSource?
    private var eventSource: CGEventSource?
    private var watchdogTimer: Timer?
    private var prefsWindow: EVPreferencesWindowController?
    private var activeBundleId: String = ""
    private let launchTime = Date()
    private var isRemoteBrowserCached: Bool = false
    private var isNativeRemoteCached: Bool = false
    private var isBrowserCached: Bool = false
    private var isBypassAppCached: Bool = false
    private var isLowPowerCached: Bool = ProcessInfo.processInfo.isLowPowerModeEnabled
    private var activeRemoteHostTitle: String = ""
    private var knownRemoteTitles: Set<String> = []
    private var axObserver: AXObserver?
    private var axObservedPid: pid_t = 0
    private var axObservedWindow: AXUIElement?
    private var mouseMonitor: Any?
    private var pendingCtrlShiftToggle = false
    private let remoteCheckQueue = DispatchQueue(label: "io.github.npst6.ev.remote-check", qos: .userInteractive)
    // Serial Remote Paste Queue state (zero race conditions + full multi-type clipboard preservation)
    private var remotePasteQueue: [String] = []
    private var remoteTrailingKeys: [UInt16] = []
    private var isDrainingRemotePaste: Bool = false
    private var savedClipboardSnapshot: [[NSPasteboard.PasteboardType: Data]]?
    private var remotePasteExpectedChangeCount: Int = -1
    private var isUpdating: Bool = false

    private static let reopenNotification = Notification.Name("io.github.npst6.EV.openPreferences")

    func applicationDidFinishLaunching(_ notification: Notification) {
        // Single-instance guard: if EV is already running, tell it to open Settings immediately (<15ms) and exit.
        if let myBundle = Bundle.main.bundleIdentifier {
            let myPid = ProcessInfo.processInfo.processIdentifier
            let others = NSRunningApplication.runningApplications(withBundleIdentifier: myBundle)
                .filter { $0.processIdentifier != myPid }
            if !others.isEmpty {
                DistributedNotificationCenter.default().post(name: Self.reopenNotification, object: nil)
                NSApp.terminate(nil)
                return
            }
        }
        DistributedNotificationCenter.default().addObserver(
            forName: Self.reopenNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            self?.openPreferences()
        }
        self.eventSource = CGEventSource(stateID: .privateState)
        let h = vietime_mac_new(config.method, config.modernTone)
        if let h = h {
            vietime_mac_set_legacy_mode(h, 1)
            vietime_mac_set_smart_restore(h, config.smartRestore ? 1 : 0)
            vietime_mac_set_auto_correct(h, config.autoCorrect ? 1 : 0)
            vietime_mac_set_remote_policy(h, config.remoteMode)
            self.handle = h
            if config.macroEnabled {
                loadMacrosIntoEngine()
            }
        }

        EVL10n.applyAppearance(config.appearanceMode)
        knownRemoteTitles = Set(config.knownRemoteHosts)
        setupStatusBar()
        if !FileManager.default.fileExists(atPath: EVMenuConfig.fileURL.path) {
            setLaunchAtLogin(true)
            config.save()
        }
        observeAppFocus()
        startEventTap(promptIfUntrusted: true)
        if config.autoUpdate && !ProcessInfo.processInfo.isLowPowerModeEnabled {
            DispatchQueue.main.asyncAfter(deadline: .now() + 5.0) { [weak self] in
                self?.checkForUpdates(silent: true)
            }
        }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        // Stay quiet in the menu bar on initial launch / login; only open Settings when user explicitly reopens EV later.
        guard Date().timeIntervalSince(launchTime) > 1.5 else {
            return false
        }
        openPreferences()
        return true
    }

    func applicationWillTerminate(_ notification: Notification) {
        watchdogTimer?.invalidate()
        watchdogTimer = nil
        if let monitor = mouseMonitor {
            NSEvent.removeMonitor(monitor)
        }
        if let tap = eventTap {
            CGEvent.tapEnable(tap: tap, enable: false)
        }
        if let h = handle {
            vietime_mac_free(h)
            handle = nil
        }
    }

    private func setupStatusBar() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        self.statusItem = item
        updateStatusIcon()
        rebuildMenu()
    }

    private func makeStatusBarBadge(vietnamese: Bool) -> NSImage {
        let size = NSSize(width: 18, height: 22)
        let letter = vietnamese ? "V" : "E"
        let font = NSFont.systemFont(ofSize: 20.0, weight: .heavy)
        let fgColor: NSColor
        let isTemplate: Bool
        if config.badgeStyle == 1 {
            // Same clean, full-size glyph as monochrome — tinted with Apple system colors, no boxy pill
            fgColor = vietnamese
                ? NSColor(calibratedRed: 0.92, green: 0.22, blue: 0.20, alpha: 1.0)
                : NSColor(calibratedRed: 0.16, green: 0.52, blue: 0.96, alpha: 1.0)
            isTemplate = false
        } else {
            fgColor = NSColor.black
            isTemplate = true
        }
        let img = NSImage(size: size, flipped: false) { rect in
            let attrStr = NSAttributedString(string: letter, attributes: [
                .font: font,
                .foregroundColor: fgColor,
            ])
            let textSize = attrStr.size()
            let origin = NSPoint(
                x: (rect.width - textSize.width) / 2.0,
                y: (rect.height - textSize.height) / 2.0 - 0.5
            )
            attrStr.draw(at: origin)
            return true
        }
        img.isTemplate = isTemplate
        return img
    }

    private func updateStatusIcon() {
        guard let btn = statusItem?.button else { return }
        btn.title = ""
        btn.attributedTitle = NSAttributedString(string: "")
        btn.image = makeStatusBarBadge(vietnamese: config.vietnameseEnabled)
        btn.imagePosition = .imageOnly
        let hk: String
        switch config.toggleHotkey {
        case "ctrl+shift": hk = "Ctrl+Shift"
        case "ctrl+shift+e": hk = "Ctrl+Shift+E"
        case "cmd+shift+e": hk = "Cmd+Shift+E"
        case "ctrl+opt+e": hk = "Ctrl+Option+E"
        default: hk = "Option+Z"
        }
        let lang = config.uiLanguage
        btn.toolTip = config.vietnameseEnabled
            ? EVL10n.t(lang, vi: "EV: Tiếng Việt (\(hk) để đổi)", en: "EV: Vietnamese (\(hk) to toggle)")
            : EVL10n.t(lang, vi: "EV: Tiếng Anh (\(hk) để đổi)", en: "EV: English (\(hk) to toggle)")
    }

    private func rebuildMenu() {
        let menu = NSMenu(title: "EV")
        let lang = config.uiLanguage

        let toggleItem = NSMenuItem(
            title: config.vietnameseEnabled
                ? EVL10n.t(lang, vi: "Tiếng Việt [V]", en: "Vietnamese [V]")
                : EVL10n.t(lang, vi: "Tiếng Anh [E]", en: "English [E]"),
            action: #selector(toggleVietnamese),
            keyEquivalent: ""
        )
        toggleItem.target = self
        toggleItem.state = config.vietnameseEnabled ? .on : .off
        menu.addItem(toggleItem)

        if !AXIsProcessTrusted() {
            let axItem = NSMenuItem(
                title: EVL10n.t(lang, vi: "⚠ Cấp quyền Trợ năng (Accessibility)…", en: "⚠ Grant Accessibility Permission…"),
                action: #selector(openAccessibilitySettings),
                keyEquivalent: ""
            )
            axItem.target = self
            menu.addItem(axItem)
        }

        menu.addItem(NSMenuItem.separator())

        let methodNames = ["Telex", "VNI", "VIQR"]
        let curMethodName = methodNames[Int(min(config.method, 2))]
        let methodParent = NSMenuItem(
            title: EVL10n.t(lang, vi: "Kiểu gõ: \(curMethodName)", en: "Input Method: \(curMethodName)"),
            action: nil,
            keyEquivalent: ""
        )
        let methodSub = NSMenu(title: EVL10n.t(lang, vi: "Kiểu gõ", en: "Input Method"))

        let telexItem = NSMenuItem(title: EVL10n.t(lang, vi: "Telex (mở rộng)", en: "Telex (Extended)"), action: #selector(selectTelex), keyEquivalent: "")
        telexItem.target = self
        telexItem.state = config.method == 0 ? .on : .off
        methodSub.addItem(telexItem)

        let vniItem = NSMenuItem(title: "VNI", action: #selector(selectVni), keyEquivalent: "")
        vniItem.target = self
        vniItem.state = config.method == 1 ? .on : .off
        methodSub.addItem(vniItem)

        let viqrItem = NSMenuItem(title: "VIQR", action: #selector(selectViqr), keyEquivalent: "")
        viqrItem.target = self
        viqrItem.state = config.method == 2 ? .on : .off
        methodSub.addItem(viqrItem)

        methodParent.submenu = methodSub
        menu.addItem(methodParent)

        let prefsItem = NSMenuItem(title: EVL10n.t(lang, vi: "Cài đặt EV…", en: "EV Settings…"), action: #selector(openPreferences), keyEquivalent: ",")
        prefsItem.target = self
        menu.addItem(prefsItem)

        menu.addItem(NSMenuItem.separator())

        let quitItem = NSMenuItem(title: EVL10n.t(lang, vi: "Thoát EV", en: "Quit EV"), action: #selector(quitApp), keyEquivalent: "q")
        quitItem.target = self
        menu.addItem(quitItem)

        statusItem?.menu = menu
    }

    private func observeAppFocus() {
        if let front = NSWorkspace.shared.frontmostApplication {
            syncFocus(bundleId: front.bundleIdentifier ?? "")
        }
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didActivateApplicationNotification,
            object: nil,
            queue: .main
        ) { [weak self] note in
            let app = note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
            self?.syncFocus(bundleId: app?.bundleIdentifier ?? "")
        }
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didWakeNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            guard let self = self else { return }
            self.pendingCtrlShiftToggle = false
            self.syncFocus(bundleId: self.activeBundleId)
        }
        NotificationCenter.default.addObserver(
            forName: NSNotification.Name.NSProcessInfoPowerStateDidChange,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            self?.isLowPowerCached = ProcessInfo.processInfo.isLowPowerModeEnabled
        }
        mouseMonitor = NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { [weak self] _ in
            guard let self = self else { return }
            // Fast path (<0.2ms): when clicking inside a browser (e.g. switching between Gmail and a known
            // Chrome Remote Desktop tab like `B660M`), immediately sync `isRemoteBrowserCached` before async scan.
            if self.isBrowserCached {
                if let pid = NSWorkspace.shared.frontmostApplication?.processIdentifier {
                    let (fastHit, fastTitle) = self.quickCheckBrowserTitle(pid: pid)
                    if fastHit {
                        self.isRemoteBrowserCached = true
                        self.activeRemoteHostTitle = fastTitle
                    } else if !fastTitle.isEmpty {
                        self.isRemoteBrowserCached = false
                        self.activeRemoteHostTitle = ""
                    }
                }
                self.refreshRemoteBrowserAsync()
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.025) { [weak self] in
                    self?.refreshRemoteBrowserAsync()
                }
            }
            self.notifyRustFocus(bundleId: self.activeBundleId, isRemoteBrowser: self.isRemoteBrowserCached)
        }
    }

    private func syncFocus(bundleId: String) {
        let switchedApp = (bundleId != activeBundleId)
        activeBundleId = bundleId
        isBrowserCached = isBrowserBundle(bundleId)
        isNativeRemoteCached = isNativeRemoteBundle(bundleId)
        isBypassAppCached = config.bypassApps.contains { $0.caseInsensitiveCompare(bundleId) == .orderedSame }
        pendingCtrlShiftToggle = false
        if switchedApp, !bundleId.isEmpty, let remembered = config.appInputStates[bundleId] {
            if config.vietnameseEnabled != remembered {
                config.vietnameseEnabled = remembered
                updateStatusIcon()
                rebuildMenu()
            }
        }
        // Instant (<0.2ms) fast-path check for known remote titles/markers, then deep AXURL check off-main-thread
        if !isBrowserBundle(bundleId) {
            isRemoteBrowserCached = false
            activeRemoteHostTitle = ""
        } else {
            if let pid = NSWorkspace.shared.frontmostApplication?.processIdentifier {
                let (fastHit, fastTitle) = quickCheckBrowserTitle(pid: pid)
                if fastHit {
                    isRemoteBrowserCached = true
                    activeRemoteHostTitle = fastTitle
                } else if !fastTitle.isEmpty {
                    isRemoteBrowserCached = false
                    activeRemoteHostTitle = ""
                }
            }
            refreshRemoteBrowserAsync()
        }
        attachBrowserTitleObserverIfNeeded(bundleId: bundleId)
        notifyRustFocus(bundleId: bundleId, isRemoteBrowser: isRemoteBrowserCached)
    }

    /// Ultra-fast (<0.2ms) title-only check so the very first keystroke after switching to a known
    /// Chrome Remote Desktop window (e.g. `B660M`) is protected immediately before the async URL scan finishes.
    private func quickCheckBrowserTitle(pid: pid_t) -> (Bool, String) {
        let appElem = AXUIElementCreateApplication(pid)
        var winObj: CFTypeRef?
        guard AXUIElementCopyAttributeValue(appElem, kAXFocusedWindowAttribute as CFString, &winObj) == .success,
              let winRef = winObj else {
            return (false, "")
        }
        let winElem = winRef as! AXUIElement
        let title = (extractAXString(winElem, attr: kAXTitleAttribute as String) ?? "")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        if !title.isEmpty && (knownRemoteTitles.contains(title) || matchesRemoteMarker(title)) {
            return (true, title)
        }
        return (false, title)
    }

    private func currentRemoteHostKey() -> String? {
        if isRemoteBrowserCached {
            let trimmed = activeRemoteHostTitle.trimmingCharacters(in: .whitespacesAndNewlines)
            return trimmed.isEmpty ? "ChromeRemote" : trimmed
        }
        if isNativeRemoteBundle(activeBundleId) {
            return activeBundleId
        }
        return nil
    }

    private func effectiveRemoteMode() -> UInt8 {
        // Automatic zero-conflict Remote Desktop handling: always yield cleanly (PassThrough)
        // so Chrome Remote Desktop / RustDesk / AnyDesk never garble or double-type characters.
        return 0
    }

    private func notifyRustFocus(bundleId: String, isRemoteBrowser: Bool) {
        guard let h = handle else { return }
        vietime_mac_set_remote_policy(h, effectiveRemoteMode())
        let effectiveBundle = isRemoteBrowser ? "com.google.Chrome.remotedesktop" : bundleId
        effectiveBundle.withCString { bPtr in
            "CGEventTap".withCString { cPtr in
                _ = vietime_mac_focus_changed(h, bPtr, cPtr)
            }
        }
    }

    private func isBrowserBundle(_ bundleId: String) -> Bool {
        let lower = bundleId.lowercased()
        let exact = [
            "com.google.chrome",
            "com.google.chrome.canary",
            "com.apple.safari",
            "company.thebrowser.browser",
            "com.brave.browser",
            "com.microsoft.edgemac",
            "org.mozilla.firefox",
            "com.operasoftware.opera",
            "com.vivaldi.vivaldi",
        ]
        if exact.contains(lower) {
            return true
        }
        // Catch Chrome/Brave/Edge installed Web Apps / PWAs (e.g. Chrome Remote Desktop PWA: com.google.Chrome.app.*)
        return lower.hasPrefix("com.google.chrome.app.")
            || lower.hasPrefix("com.brave.browser.app.")
            || lower.hasPrefix("com.microsoft.edgemac.app.")
    }

    private func refreshRemoteBrowserAsync() {
        let bundle = activeBundleId
        let pid = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
        guard pid > 0, isBrowserBundle(bundle) else {
            isRemoteBrowserCached = false
            return
        }
        remoteCheckQueue.async { [weak self] in
            guard let self = self else { return }
            let (isRemote, hostTitle) = self.queryBrowserRemoteTab(pid: pid)
            DispatchQueue.main.async {
                if self.activeBundleId == bundle {
                    let changed = (self.isRemoteBrowserCached != isRemote) || (self.activeRemoteHostTitle != hostTitle)
                    self.isRemoteBrowserCached = isRemote
                    self.activeRemoteHostTitle = isRemote ? hostTitle : ""
                    if changed {
                        self.notifyRustFocus(bundleId: bundle, isRemoteBrowser: isRemote)
                        self.rebuildMenu()
                    }
                }
            }
        }
    }

    private func detachBrowserTitleObserver() {
        if let obs = axObserver {
            CFRunLoopRemoveSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(obs), .defaultMode)
            axObserver = nil
            axObservedPid = 0
            axObservedWindow = nil
        }
    }

    private func attachWindowTitleNotification(obs: AXObserver, pid: pid_t) {
        let appElem = AXUIElementCreateApplication(pid)
        var winObj: CFTypeRef?
        guard AXUIElementCopyAttributeValue(appElem, kAXFocusedWindowAttribute as CFString, &winObj) == .success,
              let winElem = winObj else {
            return
        }
        let axWin = winElem as! AXUIElement
        let refcon = Unmanaged.passUnretained(self).toOpaque()
        if let prevWin = axObservedWindow {
            AXObserverRemoveNotification(obs, prevWin, kAXTitleChangedNotification as CFString)
        }
        AXObserverAddNotification(obs, axWin, kAXTitleChangedNotification as CFString, refcon)
        axObservedWindow = axWin
    }

    private func attachBrowserTitleObserverIfNeeded(bundleId: String) {
        guard AXIsProcessTrusted(),
              isBrowserBundle(bundleId),
              let pid = NSWorkspace.shared.frontmostApplication?.processIdentifier else {
            detachBrowserTitleObserver()
            return
        }
        if axObservedPid == pid, let obs = axObserver {
            attachWindowTitleNotification(obs: obs, pid: pid)
            return
        }
        detachBrowserTitleObserver()

        var observer: AXObserver?
        let cb: AXObserverCallback = { obs, _, notification, refcon in
            guard let refcon = refcon else { return }
            let delegate = Unmanaged<EVMenuBarAppDelegate>.fromOpaque(refcon).takeUnretainedValue()
            if (notification as String) == (kAXFocusedWindowChangedNotification as String) {
                delegate.attachWindowTitleNotification(obs: obs, pid: delegate.axObservedPid)
            }
            // Instant (<0.2ms) sync check on title change so Cmd+Tab / tab click never drops the first word
            let (fastHit, fastTitle) = delegate.quickCheckBrowserTitle(pid: delegate.axObservedPid)
            if fastHit {
                delegate.isRemoteBrowserCached = true
                delegate.activeRemoteHostTitle = fastTitle
                delegate.notifyRustFocus(bundleId: delegate.activeBundleId, isRemoteBrowser: true)
            } else if !fastTitle.isEmpty && delegate.isRemoteBrowserCached {
                delegate.isRemoteBrowserCached = false
                delegate.activeRemoteHostTitle = ""
                delegate.notifyRustFocus(bundleId: delegate.activeBundleId, isRemoteBrowser: false)
            }
            delegate.refreshRemoteBrowserAsync()
        }
        guard AXObserverCreate(pid, cb, &observer) == .success, let obs = observer else {
            return
        }
        let appElem = AXUIElementCreateApplication(pid)
        let refcon = Unmanaged.passUnretained(self).toOpaque()
        AXObserverAddNotification(obs, appElem, kAXTitleChangedNotification as CFString, refcon)
        AXObserverAddNotification(obs, appElem, kAXFocusedWindowChangedNotification as CFString, refcon)
        attachWindowTitleNotification(obs: obs, pid: pid)
        CFRunLoopAddSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(obs), .defaultMode)
        self.axObserver = obs
        self.axObservedPid = pid
    }

    private func startEventTap(promptIfUntrusted: Bool) {
        if promptIfUntrusted {
            let opts = [kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true] as CFDictionary
            _ = AXIsProcessTrustedWithOptions(opts)
        }

        let mask = CGEventMask(1 << CGEventType.keyDown.rawValue)
            | CGEventMask(1 << CGEventType.flagsChanged.rawValue)
        let refcon = Unmanaged.passUnretained(self).toOpaque()
        guard let tap = CGEvent.tapCreate(
            tap: .cgSessionEventTap,
            place: .headInsertEventTap,
            options: .defaultTap,
            eventsOfInterest: mask,
            callback: { proxy, type, event, userInfo in
                guard let userInfo = userInfo else { return Unmanaged.passUnretained(event) }
                let delegate = Unmanaged<EVMenuBarAppDelegate>.fromOpaque(userInfo).takeUnretainedValue()
                return delegate.handleCGEvent(proxy: proxy, type: type, event: event)
            },
            userInfo: refcon
        ) else {
            // Retry silently every 2s until user grants Accessibility permission
            DispatchQueue.main.asyncAfter(deadline: .now() + 2.0) { [weak self] in
                guard let self = self, self.eventTap == nil else { return }
                self.rebuildMenu()
                self.startEventTap(promptIfUntrusted: false)
            }
            return
        }

        self.eventTap = tap
        let source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, tap, 0)
        self.runLoopSource = source
        CFRunLoopAddSource(CFRunLoopGetCurrent(), source, .commonModes)
        CGEvent.tapEnable(tap: tap, enable: true)

        // Energy-efficient watchdog: handleCGEvent already re-enables on tapDisabled events;
        // 10s interval + 3s timer coalescing tolerance cuts idle CPU wakeups by 90%+.
        watchdogTimer?.invalidate()
        let wd = Timer.scheduledTimer(withTimeInterval: 10.0, repeats: true) { [weak self] _ in
            guard let self = self, let tap = self.eventTap else { return }
            if !CGEvent.tapIsEnabled(tap: tap) {
                CGEvent.tapEnable(tap: tap, enable: true)
            }
        }
        wd.tolerance = 3.0
        watchdogTimer = wd
        rebuildMenu()
    }

    private func handleCGEvent(proxy: CGEventTapProxy, type: CGEventType, event: CGEvent) -> Unmanaged<CGEvent>? {
        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
            if let tap = eventTap {
                CGEvent.tapEnable(tap: tap, enable: true)
            }
            return Unmanaged.passUnretained(event)
        }
        if type == .flagsChanged {
            let flags = event.flags
            let hasCtrl = flags.contains(.maskControl)
            let hasShift = flags.contains(.maskShift)
            let hasOther = flags.contains(.maskAlternate) || flags.contains(.maskCommand)
            if config.toggleHotkey == "ctrl+shift" {
                if hasCtrl && hasShift && !hasOther {
                    pendingCtrlShiftToggle = true
                } else if pendingCtrlShiftToggle && !hasCtrl && !hasShift && !hasOther {
                    pendingCtrlShiftToggle = false
                    DispatchQueue.main.async { [weak self] in self?.toggleVietnamese() }
                } else if hasOther {
                    pendingCtrlShiftToggle = false
                }
            }
            return Unmanaged.passUnretained(event)
        }
        guard type == .keyDown else {
            return Unmanaged.passUnretained(event)
        }
        pendingCtrlShiftToggle = false
        // Ignore our own synthetic injected events (zero infinite loops!)
        if event.getIntegerValueField(.eventSourceUserData) == EV_SYNTHETIC_TAG {
            return Unmanaged.passUnretained(event)
        }

        let flags = event.flags
        let keyCode = UInt16(event.getIntegerValueField(.keyboardEventKeycode))

        // Extract Unicode scalar from CGEvent
        var unicodeBuf = [UniChar](repeating: 0, count: 4)
        var actualLen = 0
        event.keyboardGetUnicodeString(maxStringLength: 4, actualStringLength: &actualLen, unicodeString: &unicodeBuf)
        let scalar: UInt32 = actualLen > 0 ? UInt32(unicodeBuf[0]) : 0

        // Check customizable global toggle hotkey (Option+Z, Ctrl+Option+E, Ctrl+Shift+E, Cmd+Shift+E)
        let isCtrl = flags.contains(.maskControl)
        let isOpt = flags.contains(.maskAlternate)
        let isShift = flags.contains(.maskShift)
        let isCmd = flags.contains(.maskCommand)
        let isKeyE = (keyCode == 14) // kVK_ANSI_E
        let isKeyZ = (keyCode == 6)  // kVK_ANSI_Z
        let matchedHotkey: Bool = switch config.toggleHotkey {
        case "opt+z": isOpt && !isCtrl && !isShift && !isCmd && isKeyZ
        case "ctrl+shift+e": isCtrl && isShift && !isOpt && !isCmd && isKeyE
        case "cmd+shift+e": isCmd && isShift && !isCtrl && !isOpt && isKeyE
        case "ctrl+opt+e": isCtrl && isOpt && !isShift && !isCmd && isKeyE
        default: false
        }
        if matchedHotkey {
            DispatchQueue.main.async { [weak self] in self?.toggleVietnamese() }
            return nil
        }

        // Instant Panic Reset (Ctrl+Option+Esc): drain remote paste queue, restore clipboard, reset Rust engine
        if isCtrl && isOpt && !isCmd && keyCode == 53 {
            DispatchQueue.main.async { [weak self] in self?.panicResetAll() }
            return nil
        }

        if !config.vietnameseEnabled || isBypassAppCached {
            return Unmanaged.passUnretained(event)
        }
        // Refresh cached remote-tab state quickly (25ms) when switching browser tabs via keyboard (Cmd+1..9, Ctrl+Tab)
        if isBrowserCached && (isCmd || isCtrl) {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.025) { [weak self] in
                self?.refreshRemoteBrowserAsync()
            }
        }
        // Auto-yield on any Remote Desktop app (RustDesk/AnyDesk/RDP/VNC) or Remote browser tab (Chrome Remote Desktop)
        // so local EV and remote Vietnamese IME NEVER fight each other (0us overhead).
        let curRemoteMode = effectiveRemoteMode()
        if curRemoteMode == 0 && (isRemoteBrowserCached || isNativeRemoteCached) {
            return Unmanaged.passUnretained(event)
        }
        guard let h = handle else {
            return Unmanaged.passUnretained(event)
        }

        var nsMods: UInt64 = 0
        if isShift { nsMods |= (1 << 17) }
        if isCtrl { nsMods |= (1 << 18) }
        if isOpt { nsMods |= (1 << 19) }
        if isCmd { nsMods |= (1 << 20) }

        // Smooth 60fps auto-repeat bypass: holding ANY key (Backspace, WASD in games, or macOS Press-and-Hold)
        // resets the composing word cleanly (preserving remote-browser SafeCommit mode) and passes straight through.
        if event.getIntegerValueField(.keyboardEventAutorepeat) != 0 {
            notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemoteBrowserCached)
            return Unmanaged.passUnretained(event)
        }

        let tsMs = UInt64(event.timestamp / 1_000_000)
        let res = vietime_mac_handle_key(h, keyCode, nsMods, scalar, tsMs, 0, 0)
        defer {
            if res.text_utf8 != nil {
                vietime_mac_free_string(res.text_utf8)
            }
        }

        switch res.kind {
        case VIETIME_MAC_PASS_THROUGH, VIETIME_MAC_YIELD_TO_APP, VIETIME_MAC_UNMARK_TEXT:
            return Unmanaged.passUnretained(event)
        case VIETIME_MAC_HANDLED_NO_OP:
            return nil
        case VIETIME_MAC_INSERT_TEXT:
            let text = res.text_utf8.map { String(cString: $0) } ?? ""
            if curRemoteMode == 1 && (isRemoteBrowserCached || isNativeRemoteBundle(activeBundleId)) {
                injectRemoteSafeCommit(proxy: proxy, text: text)
            } else {
                injectBackspacesAndText(proxy: proxy, backspaces: res.backspaces, text: text)
            }
            return nil
        default:
            return Unmanaged.passUnretained(event)
        }
    }

    private func matchesRemoteMarker(_ text: String) -> Bool {
        let lower = text.lowercased()
        let remoteMarkers = [
            "remotedesktop.google",
            "remotedesktop",
            "chrome remote desktop",
            "máy tính từ xa của chrome",
            "máy tính từ xa",
            "remote desktop",
            "novnc",
            "guacamole",
            "parsec",
            "rustdesk",
            "anydesk",
            "teamviewer",
            "citrix",
            "splashtop",
            "zoho assist",
            "workspaces",
            "meshcentral",
            "pikvm",
            "tinypilot",
            "kasm",
        ]
        return remoteMarkers.contains { lower.contains($0) }
    }

    private func extractAXString(_ elem: AXUIElement, attr: String) -> String? {
        var obj: CFTypeRef?
        guard AXUIElementCopyAttributeValue(elem, attr as CFString, &obj) == .success,
              let val = obj else {
            return nil
        }
        if let s = val as? String {
            return s
        }
        if let u = val as? URL {
            return u.absoluteString
        }
        return nil
    }

    private func rememberRemoteTitle(_ title: String) {
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard trimmed.count >= 2, trimmed.count <= 80 else { return }
        let lower = trimmed.lowercased()
        let genericTitles = [
            "google chrome", "chrome", "new tab", "thẻ mới", "untitled",
            "safari", "microsoft edge", "brave", "arc", "firefox",
        ]
        guard !genericTitles.contains(lower) else { return }
        DispatchQueue.main.async { [weak self] in
            guard let self = self else { return }
            if !self.knownRemoteTitles.contains(trimmed) {
                if self.knownRemoteTitles.count >= 32 {
                    self.knownRemoteTitles.removeAll()
                }
                self.knownRemoteTitles.insert(trimmed)
                self.config.knownRemoteHosts = Array(self.knownRemoteTitles).sorted()
                self.config.save()
            }
        }
    }

    private func queryBrowserRemoteTab(pid: pid_t) -> (Bool, String) {
        let appElem = AXUIElementCreateApplication(pid)

        // 1. Check focused window title, Fullscreen session title memory, & AXDocument
        var winObj: CFTypeRef?
        if AXUIElementCopyAttributeValue(appElem, kAXFocusedWindowAttribute as CFString, &winObj) == .success,
           let winRef = winObj {
            let winElem = winRef as! AXUIElement
            let winTitle = extractAXString(winElem, attr: kAXTitleAttribute as String) ?? ""
            let trimmedTitle = winTitle.trimmingCharacters(in: .whitespacesAndNewlines)
            if !trimmedTitle.isEmpty {
                // Fullscreen Session Title Memory: if we previously saw this exact title with remotedesktop.google.com,
                // keep recognizing it even when macOS Fullscreen hides Chrome's address bar!
                if knownRemoteTitles.contains(trimmedTitle) {
                    return (true, trimmedTitle)
                }
                if matchesRemoteMarker(trimmedTitle) {
                    rememberRemoteTitle(trimmedTitle)
                    return (true, trimmedTitle)
                }
            }
            if let doc = extractAXString(winElem, attr: kAXDocumentAttribute as String),
               matchesRemoteMarker(doc) {
                rememberRemoteTitle(trimmedTitle)
                return (true, trimmedTitle)
            }

            // 2. Fast ancestor walk from AXFocusedUIElement (catches AXWebArea AXURL in ~0.3ms)
            var focusedObj: CFTypeRef?
            if AXUIElementCopyAttributeValue(appElem, kAXFocusedUIElementAttribute as CFString, &focusedObj) == .success,
               let fRef = focusedObj {
                var cur: AXUIElement = fRef as! AXUIElement
                for _ in 0..<12 {
                    if let urlStr = extractAXString(cur, attr: "AXURL"), matchesRemoteMarker(urlStr) {
                        rememberRemoteTitle(trimmedTitle)
                        return (true, trimmedTitle)
                    }
                    var parentObj: CFTypeRef?
                    guard AXUIElementCopyAttributeValue(cur, kAXParentAttribute as CFString, &parentObj) == .success,
                          let pRef = parentObj else {
                        break
                    }
                    cur = pRef as! AXUIElement
                }
            }

            // 3. Shallow BFS on AXWindow to inspect Chrome/Safari/Edge/Brave address bar (AXTextField AXValue) & AXWebArea AXURL
            var queue: [AXUIElement] = [winElem]
            var visited = 0
            while !queue.isEmpty && visited < 160 {
                let cur = queue.removeFirst()
                visited += 1
                let role = extractAXString(cur, attr: kAXRoleAttribute as String) ?? ""
                if role == "AXWebArea" {
                    if let urlStr = extractAXString(cur, attr: "AXURL"), matchesRemoteMarker(urlStr) {
                        rememberRemoteTitle(trimmedTitle)
                        return (true, trimmedTitle)
                    }
                } else if role == "AXTextField" || role == "AXComboBox" {
                    if let val = extractAXString(cur, attr: kAXValueAttribute as String),
                       matchesRemoteMarker(val) {
                        rememberRemoteTitle(trimmedTitle)
                        return (true, trimmedTitle)
                    }
                }
                var childrenObj: CFTypeRef?
                if AXUIElementCopyAttributeValue(cur, kAXChildrenAttribute as CFString, &childrenObj) == .success,
                   let children = childrenObj as? [AXUIElement] {
                    queue.append(contentsOf: children)
                }
            }
        }
        return (false, "")
    }

    private func injectBackspacesAndText(proxy: CGEventTapProxy, backspaces: Int, text: String) {
        // Use persistent `.privateState` source and printable non-letter keyCode `0x2A` (`kVK_ANSI_Backslash`):
        // - `0xFE` is out-of-range and dropped by WindowServer/Chromium.
        // - `0x00` (`kVK_ANSI_A`) collides during fast `a`->`f`/`r`/`s` rollover (`chào`, `vào`, `cả`, `các`).
        // - `0x2A` is a valid printable ANSI keycode that never collides with any `a-z` key.
        // Pace multi-backspace & UTF-16 injection slightly so Chromium/Electron IPC never reorders
        // synthetic backspaces against incoming physical keys (prevents `rồi` + fast key -> `ồiy`).
        let src = self.eventSource ?? CGEventSource(stateID: .privateState)
        for _ in 0..<backspaces {
            if let down = CGEvent(keyboardEventSource: src, virtualKey: 0x33, keyDown: true),
               let up = CGEvent(keyboardEventSource: src, virtualKey: 0x33, keyDown: false) {
                down.flags = []
                up.flags = []
                down.setIntegerValueField(.eventSourceUserData, value: EV_SYNTHETIC_TAG)
                up.setIntegerValueField(.eventSourceUserData, value: EV_SYNTHETIC_TAG)
                down.tapPostEvent(proxy)
                up.tapPostEvent(proxy)
            }
        }
        if backspaces > 0 {
            // Hardware-adaptive ultra-low micro-pacing (zero ObjC bridge call on hot path):
            // Apple Silicon handles single-backspace tone updates at 120us and multi-backspace at 240us.
            #if arch(arm64)
            let pacingUs: useconds_t = isLowPowerCached ? 650 : (backspaces == 1 ? 120 : 240)
            #else
            let pacingUs: useconds_t = 650
            #endif
            usleep(pacingUs)
        }
        for unit in text.utf16 {
            var ch = unit
            if let down = CGEvent(keyboardEventSource: src, virtualKey: 0x2A, keyDown: true),
               let up = CGEvent(keyboardEventSource: src, virtualKey: 0x2A, keyDown: false) {
                down.flags = []
                up.flags = []
                down.setIntegerValueField(.eventSourceUserData, value: EV_SYNTHETIC_TAG)
                up.setIntegerValueField(.eventSourceUserData, value: EV_SYNTHETIC_TAG)
                down.keyboardSetUnicodeString(stringLength: 1, unicodeString: &ch)
                up.keyboardSetUnicodeString(stringLength: 1, unicodeString: &ch)
                down.tapPostEvent(proxy)
                up.tapPostEvent(proxy)
            }
        }
    }

    private func isNativeRemoteBundle(_ bundleId: String) -> Bool {
        let lower = bundleId.lowercased()
        let kws = ["rustdesk", "anydesk", "teamviewer", "rdc", "vnc", "parsec", "splashtop", "nomachine", "moonlight", "screensharing", "todesk", "sunlogin", "utm", "vmware", "parallels", "virtualbox"]
        return kws.contains { lower.contains($0) }
    }

    private func ansiKeyCodeForAscii(_ ch: Character) -> (UInt16, Bool)? {
        let map: [Character: (UInt16, Bool)] = [
            "a": (0x00, false), "s": (0x01, false), "d": (0x02, false), "f": (0x03, false),
            "h": (0x04, false), "g": (0x05, false), "z": (0x06, false), "x": (0x07, false),
            "c": (0x08, false), "v": (0x09, false), "b": (0x0B, false), "q": (0x0C, false),
            "w": (0x0D, false), "e": (0x0E, false), "r": (0x0F, false), "y": (0x10, false),
            "t": (0x11, false), "1": (0x12, false), "2": (0x13, false), "3": (0x14, false),
            "4": (0x15, false), "6": (0x16, false), "5": (0x17, false), "=": (0x18, false),
            "9": (0x19, false), "7": (0x1A, false), "-": (0x1B, false), "8": (0x1C, false),
            "0": (0x1D, false), "]": (0x1E, false), "o": (0x1F, false), "u": (0x20, false),
            "[": (0x21, false), "i": (0x22, false), "p": (0x23, false), "l": (0x25, false),
            "j": (0x26, false), "'": (0x27, false), "k": (0x28, false), ";": (0x29, false),
            "\\": (0x2A, false), ",": (0x2B, false), "/": (0x2C, false), "n": (0x2D, false),
            "m": (0x2E, false), ".": (0x2F, false), "`": (0x32, false), " ": (0x31, false),
            "\n": (0x24, false), "\t": (0x30, false),
        ]
        if let hit = map[ch] { return hit }
        let lower = Character(ch.lowercased())
        if lower != ch, let hit = map[lower] { return (hit.0, true) }
        return nil
    }

    /// Snapshot all NSPasteboard items (images, files, RTF, plain text) up to 10 MB total.
    private func snapshotPasteboard(_ pb: NSPasteboard) -> [[NSPasteboard.PasteboardType: Data]] {
        var result: [[NSPasteboard.PasteboardType: Data]] = []
        var totalBytes = 0
        let maxBytes = 10 * 1024 * 1024
        for item in pb.pasteboardItems ?? [] {
            var map: [NSPasteboard.PasteboardType: Data] = [:]
            for t in item.types {
                if let d = item.data(forType: t), totalBytes + d.count <= maxBytes {
                    map[t] = d
                    totalBytes += d.count
                }
            }
            if !map.isEmpty {
                result.append(map)
            }
        }
        return result
    }

    private func restorePasteboard(_ pb: NSPasteboard, snapshot: [[NSPasteboard.PasteboardType: Data]]) {
        pb.clearContents()
        guard !snapshot.isEmpty else { return }
        var items: [NSPasteboardItem] = []
        for map in snapshot {
            let item = NSPasteboardItem()
            for (t, d) in map {
                item.setData(d, forType: t)
            }
            items.append(item)
        }
        pb.writeObjects(items)
    }

    private func postSyntheticKey(vk: UInt16, flags: CGEventFlags) {
        let src = self.eventSource ?? CGEventSource(stateID: .privateState)
        if let down = CGEvent(keyboardEventSource: src, virtualKey: vk, keyDown: true),
           let up = CGEvent(keyboardEventSource: src, virtualKey: vk, keyDown: false) {
            down.flags = flags
            up.flags = flags
            down.setIntegerValueField(.eventSourceUserData, value: EV_SYNTHETIC_TAG)
            up.setIntegerValueField(.eventSourceUserData, value: EV_SYNTHETIC_TAG)
            down.post(tap: .cghidEventTap)
            up.post(tap: .cghidEventTap)
        }
    }

    /// Sends completed Vietnamese words into Chrome Remote Desktop / VNC / RustDesk when the remote host
    /// has NO Vietnamese IME (remoteMode == 1):
    /// - Pure ASCII words (when paste queue is idle) use true ANSI virtual keycodes (never 0x2A `\`).
    /// - Words containing Vietnamese Unicode diacritics (or arriving while queue is draining) enter a
    ///   strict Serial FIFO Paste Queue with coalescing, full multi-type clipboard preservation,
    ///   Transient/Concealed privacy markers, and causal Enter/Tab ordering.
    private func injectRemoteSafeCommit(proxy: CGEventTapProxy, text: String) {
        guard !text.isEmpty else { return }
        let src = self.eventSource ?? CGEventSource(stateID: .privateState)
        let isPureAscii = text.unicodeScalars.allSatisfy { $0.value < 128 }
        if isPureAscii && !isDrainingRemotePaste && remotePasteQueue.isEmpty {
            var allMapped = true
            for ch in text {
                guard let (vk, needShift) = ansiKeyCodeForAscii(ch) else {
                    allMapped = false
                    break
                }
                if let down = CGEvent(keyboardEventSource: src, virtualKey: vk, keyDown: true),
                   let up = CGEvent(keyboardEventSource: src, virtualKey: vk, keyDown: false) {
                    let f: CGEventFlags = needShift ? .maskShift : []
                    down.flags = f
                    up.flags = f
                    down.setIntegerValueField(.eventSourceUserData, value: EV_SYNTHETIC_TAG)
                    up.setIntegerValueField(.eventSourceUserData, value: EV_SYNTHETIC_TAG)
                    down.tapPostEvent(proxy)
                    up.tapPostEvent(proxy)
                }
            }
            if allMapped { return }
        }

        // Preserve causal ordering when a word ends with Enter (\n) or Tab (\t)
        var body = text
        var trailingKey: UInt16? = nil
        if body.hasSuffix("\n") {
            body.removeLast()
            trailingKey = 0x24 // kVK_Return
        } else if body.hasSuffix("\t") {
            body.removeLast()
            trailingKey = 0x30 // kVK_Tab
        }

        DispatchQueue.main.async { [weak self] in
            guard let self = self else { return }
            if !body.isEmpty {
                self.remotePasteQueue.append(body)
            }
            if let tk = trailingKey {
                self.remoteTrailingKeys.append(tk)
            }
            if !self.isDrainingRemotePaste {
                self.isDrainingRemotePaste = true
                self.savedClipboardSnapshot = self.snapshotPasteboard(NSPasteboard.general)
                self.drainRemotePasteQueue()
            }
        }
    }

    /// Posts a physical modifier-down -> V down/up -> modifier-up sequence so Chrome Remote Desktop
    /// and VNC/RDP HID handlers see a real Ctrl+V / Ctrl+Shift+V / Cmd+V chord (not bare 'v').
    private func postPhysicalPasteChord(style: UInt8) {
        let src = self.eventSource ?? CGEventSource(stateID: .privateState)
        let modKeys: [(UInt16, CGEventFlags)]
        let combinedFlags: CGEventFlags
        switch style {
        case 1: // Linux / Terminal Ctrl+Shift+V
            modKeys = [(0x3B, .maskControl), (0x38, [.maskControl, .maskShift])]
            combinedFlags = [.maskControl, .maskShift]
        case 2: // macOS Cmd+V
            modKeys = [(0x37, .maskCommand)]
            combinedFlags = .maskCommand
        default: // Windows Ctrl+V
            modKeys = [(0x3B, .maskControl)]
            combinedFlags = .maskControl
        }

        // 1. Physical modifier key(s) down
        for (mk, fl) in modKeys {
            if let ev = CGEvent(keyboardEventSource: src, virtualKey: mk, keyDown: true) {
                ev.flags = fl
                ev.setIntegerValueField(.eventSourceUserData, value: EV_SYNTHETIC_TAG)
                ev.post(tap: .cghidEventTap)
            }
        }
        usleep(8_000)

        // 2. Physical V down & up with combined flags
        if let vDown = CGEvent(keyboardEventSource: src, virtualKey: 0x09, keyDown: true),
           let vUp = CGEvent(keyboardEventSource: src, virtualKey: 0x09, keyDown: false) {
            vDown.flags = combinedFlags
            vUp.flags = combinedFlags
            vDown.setIntegerValueField(.eventSourceUserData, value: EV_SYNTHETIC_TAG)
            vUp.setIntegerValueField(.eventSourceUserData, value: EV_SYNTHETIC_TAG)
            vDown.post(tap: .cghidEventTap)
            usleep(6_000)
            vUp.post(tap: .cghidEventTap)
        }
        usleep(8_000)

        // 3. Physical modifier key(s) up in reverse order
        for (mk, _) in modKeys.reversed() {
            if let ev = CGEvent(keyboardEventSource: src, virtualKey: mk, keyDown: false) {
                ev.flags = []
                ev.setIntegerValueField(.eventSourceUserData, value: EV_SYNTHETIC_TAG)
                ev.post(tap: .cghidEventTap)
            }
        }
    }

    private func drainRemotePasteQueue() {
        let pb = NSPasteboard.general
        if !remotePasteQueue.isEmpty {
            // Coalesce all pending chunks into one atomic paste (eliminates fast-typing race conditions)
            let batch = remotePasteQueue.joined()
            remotePasteQueue.removeAll()

            let item = NSPasteboardItem()
            item.setString(batch, forType: .string)
            // Use TransientType + AutoGeneratedType (NOT ConcealedType — Chromium blocks web apps like
            // Chrome Remote Desktop from reading ConcealedType clipboards!).
            let emptyData = Data()
            item.setData(emptyData, forType: NSPasteboard.PasteboardType("org.nspasteboard.TransientType"))
            item.setData(emptyData, forType: NSPasteboard.PasteboardType("org.nspasteboard.AutoGeneratedType"))
            pb.clearContents()
            pb.writeObjects([item])
            remotePasteExpectedChangeCount = pb.changeCount

            let style = config.remotePasteStyle
            // Allow ~65ms for Chrome Remote Desktop WebRTC clipboard sync before sending physical Ctrl+V
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.065) { [weak self] in
                guard let self = self else { return }
                self.postPhysicalPasteChord(style: style)
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.095) { [weak self] in
                    self?.drainRemotePasteQueue()
                }
            }
            return
        }

        // Flush any trailing Enter/Tab strictly AFTER all text chunks finished pasting
        if !remoteTrailingKeys.isEmpty {
            let keys = remoteTrailingKeys
            remoteTrailingKeys.removeAll()
            for vk in keys {
                postSyntheticKey(vk: vk, flags: [])
            }
        }

        // Restore original multi-type clipboard once WebRTC paste has settled (~300ms)
        let expectedCount = remotePasteExpectedChangeCount
        let snapshot = savedClipboardSnapshot
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.30) { [weak self] in
            guard let self = self else { return }
            if !self.remotePasteQueue.isEmpty || !self.remoteTrailingKeys.isEmpty {
                self.drainRemotePasteQueue()
                return
            }
            if let snap = snapshot, pb.changeCount == expectedCount {
                self.restorePasteboard(pb, snapshot: snap)
            }
            self.savedClipboardSnapshot = nil
            self.isDrainingRemotePaste = false
        }
    }

    @objc private func selectRemotePassThrough() {
        config.remoteMode = 0
        if let key = currentRemoteHostKey() {
            config.remoteModeByHost[key] = 0
        }
        notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemoteBrowserCached)
        config.save()
        rebuildMenu()
    }

    @objc private func selectRemoteSafeCommit() {
        config.remoteMode = 1
        if let key = currentRemoteHostKey() {
            config.remoteModeByHost[key] = 1
        }
        notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemoteBrowserCached)
        config.save()
        rebuildMenu()
    }

    @objc private func selectRemotePasteCtrlV() { config.remotePasteStyle = 0; config.save(); rebuildMenu() }
    @objc private func selectRemotePasteCtrlShiftV() { config.remotePasteStyle = 1; config.save(); rebuildMenu() }
    @objc private func selectRemotePasteCmdV() { config.remotePasteStyle = 2; config.save(); rebuildMenu() }

    @objc private func toggleVietnamese() {
        config.vietnameseEnabled.toggle()
        if !activeBundleId.isEmpty {
            config.appInputStates[activeBundleId] = config.vietnameseEnabled
        }
        config.save()
        updateStatusIcon()
        rebuildMenu()
    }

    @objc private func selectTelex() { config.method = 0; applyAndSave() }
    @objc private func selectVni() { config.method = 1; applyAndSave() }
    @objc private func selectViqr() { config.method = 2; applyAndSave() }
    @objc private func toggleTone() { config.modernTone = config.modernTone == 0 ? 1 : 0; applyAndSave() }

    @objc private func openAccessibilitySettings() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
            NSWorkspace.shared.open(url)
        }
    }

    private func isNewerVersion(_ remote: String, than local: String) -> Bool {
        let r = remote.trimmingCharacters(in: CharacterSet(charactersIn: "vV ")).split(separator: ".").compactMap { Int($0) }
        let l = local.trimmingCharacters(in: CharacterSet(charactersIn: "vV ")).split(separator: ".").compactMap { Int($0) }
        let n = max(r.count, l.count)
        for i in 0..<n {
            let rv = i < r.count ? r[i] : 0
            let lv = i < l.count ? l[i] : 0
            if rv != lv { return rv > lv }
        }
        return false
    }

    private func checkForUpdates(silent: Bool) {
        let lang = config.uiLanguage
        if !silent {
            prefsWindow?.setUpdateStatus(
                EVL10n.t(lang, vi: "Đang kiểm tra cập nhật…", en: "Checking for updates…"),
                isBusy: true,
                color: .secondaryLabelColor
            )
        }
        guard let url = URL(string: "https://api.github.com/repos/npst6/EV/releases/latest") else { return }
        var req = URLRequest(url: url)
        req.timeoutInterval = 8
        req.setValue("EV-AutoUpdater", forHTTPHeaderField: "User-Agent")

        // Use an ephemeral URLSession (zero disk/SQLite cache) with strict TLS 1.2+
        let cfg = URLSessionConfiguration.ephemeral
        cfg.urlCache = nil
        cfg.requestCachePolicy = .reloadIgnoringLocalCacheData
        cfg.tlsMinimumSupportedProtocolVersion = .TLSv12
        let session = URLSession(configuration: cfg)
        session.dataTask(with: req) { [weak self] data, _, err in
            defer { session.finishTasksAndInvalidate() }
            guard let self = self else { return }
            let currentVer = (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String) ?? "0.9.7"
            let curLang = self.config.uiLanguage
            guard err == nil,
                  let data = data,
                  let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let tagName = json["tag_name"] as? String else {
                if !silent {
                    DispatchQueue.main.async {
                        self.prefsWindow?.setUpdateStatus(
                            EVL10n.t(curLang, vi: "Không kết nối được GitHub Releases", en: "Could not reach GitHub Releases"),
                            isBusy: false,
                            color: .systemOrange
                        )
                    }
                }
                return
            }

            DispatchQueue.main.async {
                if self.isNewerVersion(tagName, than: currentVer) {
                    self.prefsWindow?.setUpdateStatus(
                        EVL10n.t(curLang, vi: "Có bản mới \(tagName) (hiện tại v\(currentVer))", en: "Update available: \(tagName) (current v\(currentVer))"),
                        isBusy: false,
                        color: .systemBlue
                    )
                    let alert = NSAlert()
                    alert.messageText = EVL10n.t(curLang, vi: "Đã có phiên bản EV mới (\(tagName))", en: "New EV Version Available (\(tagName))")
                    alert.informativeText = EVL10n.t(
                        curLang,
                        vi: "Phiên bản hiện tại: v\(currentVer). Tải xuống, xác thực SHA-256 và cập nhật tự động ngay?",
                        en: "Current version: v\(currentVer). Download, verify SHA-256, and update automatically now?"
                    )
                    alert.addButton(withTitle: EVL10n.t(curLang, vi: "Cập nhật ngay", en: "Update Now"))
                    alert.addButton(withTitle: EVL10n.t(curLang, vi: "Để sau", en: "Later"))
                    NSApp.activate(ignoringOtherApps: true)
                    if let win = self.prefsWindow?.window, win.isVisible {
                        alert.beginSheetModal(for: win) { resp in
                            if resp == .alertFirstButtonReturn {
                                self.runAutoUpdateInstaller()
                            }
                        }
                    } else {
                        alert.window.center()
                        if alert.runModal() == .alertFirstButtonReturn {
                            self.runAutoUpdateInstaller()
                        }
                    }
                } else if !silent {
                    self.prefsWindow?.setUpdateStatus(
                        EVL10n.t(curLang, vi: "✓ Đang ở bản mới nhất (v\(currentVer))", en: "✓ Up to date (v\(currentVer))"),
                        isBusy: false,
                        color: .systemGreen
                    )
                }
            }
        }.resume()
    }

    private func panicResetAll() {
        pendingCtrlShiftToggle = false
        remotePasteQueue.removeAll()
        remoteTrailingKeys.removeAll()
        if let snap = savedClipboardSnapshot {
            let pb = NSPasteboard.general
            if pb.changeCount == remotePasteExpectedChangeCount {
                restorePasteboard(pb, snapshot: snap)
            }
            savedClipboardSnapshot = nil
        }
        isDrainingRemotePaste = false
        notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemoteBrowserCached)
    }

    private func runAutoUpdateInstaller() {
        guard !isUpdating else { return }
        isUpdating = true
        let lang = config.uiLanguage
        prefsWindow?.setUpdateStatus(
            EVL10n.t(lang, vi: "Đang tải & xác thực SHA-256…", en: "Downloading & verifying SHA-256…"),
            isBusy: true,
            color: .systemBlue
        )
        let proc = Process()
        proc.executableURL = URL(fileURLWithPath: "/bin/bash")
        proc.arguments = [
            "-c",
            "curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/npst6/EV/main/scripts/install-macos.sh | bash"
        ]
        proc.terminationHandler = { [weak self] p in
            DispatchQueue.main.async {
                guard let self = self else { return }
                self.isUpdating = false
                let curLang = self.config.uiLanguage
                if p.terminationStatus == 0 {
                    self.prefsWindow?.setUpdateStatus(
                        EVL10n.t(curLang, vi: "✓ Đã cập nhật EV thành công", en: "✓ EV updated successfully"),
                        isBusy: false,
                        color: .systemGreen
                    )
                } else {
                    self.prefsWindow?.setUpdateStatus(
                        EVL10n.t(curLang, vi: "⚠ Lỗi tải hoặc sai SHA-256 (bản cũ vẫn an toàn)", en: "⚠ Download or SHA-256 error (current version safe)"),
                        isBusy: false,
                        color: .systemOrange
                    )
                }
            }
        }
        do {
            try proc.run()
        } catch {
            isUpdating = false
            prefsWindow?.setUpdateStatus(
                EVL10n.t(lang, vi: "⚠ Không khởi chạy được trình cập nhật", en: "⚠ Failed to launch updater"),
                isBusy: false,
                color: .systemOrange
            )
        }
    }

    @objc private func openPreferences() {
        if let existing = self.prefsWindow {
            existing.syncLiveState(enabled: config.vietnameseEnabled, method: config.method)
            existing.window?.center()
            existing.showWindow(nil)
            NSApp.activate(ignoringOtherApps: true)
            return
        }
        let initial = EVPrefsState(
            enabled: config.vietnameseEnabled,
            launchAtLogin: isLaunchAtLoginEnabled(),
            method: config.method,
            modernTone: config.modernTone != 0,
            smartRestore: config.smartRestore,
            autoCorrect: config.autoCorrect,
            macroEnabled: config.macroEnabled,
            badgeStyle: config.badgeStyle,
            remoteMode: config.remoteMode,
            autoUpdate: config.autoUpdate,
            toggleHotkey: config.toggleHotkey,
            uiLanguage: config.uiLanguage,
            appearanceMode: config.appearanceMode,
            macros: config.macros,
            bypassApps: config.bypassApps
        )
        let controller = EVPreferencesWindowController(
            state: initial,
            onApply: { [weak self] st in
                guard let self = self else { return }
                let oldAppearance = self.config.appearanceMode
                let oldEnabled = self.config.vietnameseEnabled
                let oldMethod = self.config.method
                let oldBadge = self.config.badgeStyle
                let oldLang = self.config.uiLanguage
                let oldHotkey = self.config.toggleHotkey
                let oldLaunch = self.isLaunchAtLoginEnabled()
                let oldMacros = self.config.macros

                self.config.vietnameseEnabled = st.enabled
                self.config.method = st.method
                self.config.modernTone = st.modernTone ? 1 : 0
                self.config.smartRestore = st.smartRestore
                self.config.autoCorrect = st.autoCorrect
                self.config.macroEnabled = st.macroEnabled
                self.config.badgeStyle = st.badgeStyle
                self.config.remoteMode = st.remoteMode
                self.config.autoUpdate = st.autoUpdate
                self.config.toggleHotkey = st.toggleHotkey
                self.config.uiLanguage = st.uiLanguage
                self.config.appearanceMode = st.appearanceMode
                self.config.macros = st.macros
                self.config.bypassApps = st.bypassApps
                self.isBypassAppCached = st.bypassApps.contains { $0.caseInsensitiveCompare(self.activeBundleId) == .orderedSame }

                if oldAppearance != st.appearanceMode {
                    EVL10n.applyAppearance(st.appearanceMode)
                }
                if oldLaunch != st.launchAtLogin {
                    self.setLaunchAtLogin(st.launchAtLogin)
                }
                if let h = self.handle {
                    vietime_mac_set_config(h, self.config.method, self.config.modernTone)
                    vietime_mac_set_smart_restore(h, st.smartRestore ? 1 : 0)
                    vietime_mac_set_auto_correct(h, st.autoCorrect ? 1 : 0)
                    vietime_mac_set_remote_policy(h, st.remoteMode)
                }
                self.config.save()
                if oldEnabled != st.enabled || oldBadge != st.badgeStyle || oldLang != st.uiLanguage || oldHotkey != st.toggleHotkey {
                    self.updateStatusIcon()
                }
                if oldEnabled != st.enabled || oldMethod != st.method || oldLang != st.uiLanguage {
                    self.rebuildMenu()
                }
                if st.macroEnabled && oldMacros != st.macros {
                    self.loadMacrosIntoEngine()
                }
            },
            onExportDiag: { [weak self] in self?.exportDiagnostics() },
            onConvertClipboard: { [weak self] mode in self?.convertClipboardCharset(mode: mode) },
            onCheckUpdates: { [weak self] in self?.checkForUpdates(silent: false) },
            onWindowClose: { [weak self] in self?.prefsWindow = nil }
        )
        self.prefsWindow = controller
        controller.showWindow(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    private func convertClipboardCharset(mode: UInt8) {
        let pb = NSPasteboard.general
        guard let str = pb.string(forType: .string), !str.isEmpty else { return }
        str.withCString { ptr in
            if let outPtr = vietime_mac_convert_charset(ptr, mode) {
                defer { vietime_mac_free_string(outPtr) }
                let converted = String(cString: outPtr)
                pb.clearContents()
                pb.setString(converted, forType: .string)
            }
        }
    }

    @objc private func exportDiagnostics() {
        guard let h = handle, let ptr = vietime_mac_export_diagnostics_json(h) else { return }
        defer { vietime_mac_free_string(ptr) }
        let json = String(cString: ptr)
        let outURL = URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Desktop/ev-diagnostics.json")
        try? json.write(to: outURL, atomically: true, encoding: .utf8)
        try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: outURL.path)
    }

    private var launchAgentURL: URL {
        URL(fileURLWithPath: NSHomeDirectory())
            .appendingPathComponent("Library/LaunchAgents/io.github.npst6.EV.plist")
    }

    private func isLaunchAtLoginEnabled() -> Bool {
        FileManager.default.fileExists(atPath: launchAgentURL.path)
    }

    private func setLaunchAtLogin(_ enabled: Bool) {
        let url = launchAgentURL
        DispatchQueue.global(qos: .utility).async {
            let fm = FileManager.default
            if !enabled {
                try? fm.removeItem(at: url)
            } else {
                let dir = url.deletingLastPathComponent()
                try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
                let plist: [String: Any] = [
                    "Label": "io.github.npst6.EV",
                    "ProgramArguments": ["/Applications/EV.app/Contents/MacOS/EV"],
                    "RunAtLoad": true,
                    "KeepAlive": false,
                ]
                if let data = try? PropertyListSerialization.data(fromPropertyList: plist, format: .xml, options: 0) {
                    try? data.write(to: url, options: .atomic)
                }
            }
        }
    }

    @objc private func toggleLaunchAtLogin() {
        setLaunchAtLogin(!isLaunchAtLoginEnabled())
        rebuildMenu()
    }

    @objc private func quitApp() {
        NSApp.terminate(nil)
    }

    private func applyAndSave() {
        if let h = handle {
            vietime_mac_set_config(h, config.method, config.modernTone)
        }
        config.save()
        updateStatusIcon()
        rebuildMenu()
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
}

@main
enum EVMenuBarEntry {
    @MainActor
    static var sharedDelegate: EVMenuBarAppDelegate?

    @MainActor
    static func main() {
        let app = NSApplication.shared
        let delegate = EVMenuBarAppDelegate()
        sharedDelegate = delegate
        app.delegate = delegate
        app.setActivationPolicy(.accessory)
        app.run()
    }
}
