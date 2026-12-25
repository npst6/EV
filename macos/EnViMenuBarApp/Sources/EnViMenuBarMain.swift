// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import ApplicationServices
import Carbon
import Cocoa
import CryptoKit
import Darwin

// Per-process random synthetic event nonce (prevents static tag spoofing across processes).
private let ENVI_SYNTHETIC_TAG: Int64 = Int64(((UInt32(bitPattern: getpid()) &* 2_654_435_761) ^ arc4random()) | 1)

private struct EnViMenuConfig: Codable {
    var method: UInt8 = 0 // 0=Telex, 1=VNI, 2=VIQR
    var modernTone: UInt8 = 1
    var vietnameseEnabled: Bool = true
    var smartRestore: Bool = true
    var autoCorrect: Bool = true
    var autoCapitalize: Bool = false
    var quickTyping: Bool = false
    var macroInEnglish: Bool = false
    var toggleSound: Bool = false
    /// Ghi ý người dùng, để bản cập nhật / dọn máy làm mất mục khởi động thì tự đăng ký lại.
    var launchAtLogin: Bool = true
    /// Chủ dự án chốt 25/12/2026: mặc định tự tắt bộ gõ khác, không hỏi.
    var quitRivals: Bool = true
    var wStandaloneUHorn: Bool = true
    var macroEnabled: Bool = true
    var badgeStyle: UInt8 = 0 // 0=Minimal monochrome V/E, 1=Colored badge
    var remoteMode: UInt8 = 0 // 0=PassThroughToRemote (default), 1=LocalSafeCommit
    var knownRemoteHosts: [String] = []
    var autoUpdate: Bool = true
    var toggleHotkey: String = "ctrl+shift"
    var uiLanguage: String = "auto" // "auto" | "vi" | "en"
    var appearanceMode: UInt8 = 0 // 0=System, 1=Light, 2=Dark
    private var stored = StoredPrivateSettings()
    var macros: [String: String] {
        get { stored.settings.macros }
        set { stored.settings.macros = newValue }
    }
    var bypassApps: [String] {
        get { stored.settings.bypassApps }
        set { stored.settings.bypassApps = newValue }
    }
    var appInputStates: [String: Bool] {
        get { stored.settings.appInputStates }
        set { stored.settings.appInputStates = newValue }
    }

    enum CodingKeys: String, CodingKey {
        case method, modernTone, vietnameseEnabled, smartRestore, autoCorrect, autoCapitalize, quickTyping, macroInEnglish, toggleSound, launchAtLogin, quitRivals, wStandaloneUHorn, macroEnabled
        case badgeStyle, remoteMode, knownRemoteHosts, autoUpdate, toggleHotkey, uiLanguage, appearanceMode
    }

    init() {}

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        method = try c.decodeIfPresent(UInt8.self, forKey: .method) ?? 0
        modernTone = try c.decodeIfPresent(UInt8.self, forKey: .modernTone) ?? 1
        vietnameseEnabled = try c.decodeIfPresent(Bool.self, forKey: .vietnameseEnabled) ?? true
        smartRestore = try c.decodeIfPresent(Bool.self, forKey: .smartRestore) ?? true
        autoCorrect = try c.decodeIfPresent(Bool.self, forKey: .autoCorrect) ?? true
        autoCapitalize = try c.decodeIfPresent(Bool.self, forKey: .autoCapitalize) ?? false
        quickTyping = try c.decodeIfPresent(Bool.self, forKey: .quickTyping) ?? false
        macroInEnglish = try c.decodeIfPresent(Bool.self, forKey: .macroInEnglish) ?? false
        toggleSound = try c.decodeIfPresent(Bool.self, forKey: .toggleSound) ?? false
        launchAtLogin = try c.decodeIfPresent(Bool.self, forKey: .launchAtLogin) ?? true
        quitRivals = try c.decodeIfPresent(Bool.self, forKey: .quitRivals) ?? true
        wStandaloneUHorn = try c.decodeIfPresent(Bool.self, forKey: .wStandaloneUHorn) ?? true
        macroEnabled = try c.decodeIfPresent(Bool.self, forKey: .macroEnabled) ?? true
        badgeStyle = try c.decodeIfPresent(UInt8.self, forKey: .badgeStyle) ?? 0
        remoteMode = try c.decodeIfPresent(UInt8.self, forKey: .remoteMode) ?? 0
        knownRemoteHosts = try c.decodeIfPresent([String].self, forKey: .knownRemoteHosts) ?? []
        autoUpdate = try c.decodeIfPresent(Bool.self, forKey: .autoUpdate) ?? true
        toggleHotkey = try c.decodeIfPresent(String.self, forKey: .toggleHotkey) ?? "ctrl+shift"
        uiLanguage = try c.decodeIfPresent(String.self, forKey: .uiLanguage) ?? "auto"
        appearanceMode = try c.decodeIfPresent(UInt8.self, forKey: .appearanceMode) ?? 0
        stored = try StoredPrivateSettings(from: decoder, key: SecretBox.key)
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(method, forKey: .method)
        try c.encode(modernTone, forKey: .modernTone)
        try c.encode(vietnameseEnabled, forKey: .vietnameseEnabled)
        try c.encode(smartRestore, forKey: .smartRestore)
        try c.encode(autoCorrect, forKey: .autoCorrect)
        try c.encode(autoCapitalize, forKey: .autoCapitalize)
        try c.encode(quickTyping, forKey: .quickTyping)
        try c.encode(macroInEnglish, forKey: .macroInEnglish)
        try c.encode(toggleSound, forKey: .toggleSound)
        try c.encode(launchAtLogin, forKey: .launchAtLogin)
        try c.encode(quitRivals, forKey: .quitRivals)
        try c.encode(wStandaloneUHorn, forKey: .wStandaloneUHorn)
        try c.encode(macroEnabled, forKey: .macroEnabled)
        try c.encode(badgeStyle, forKey: .badgeStyle)
        try c.encode(remoteMode, forKey: .remoteMode)
        try c.encode(knownRemoteHosts, forKey: .knownRemoteHosts)
        try c.encode(autoUpdate, forKey: .autoUpdate)
        try c.encode(toggleHotkey, forKey: .toggleHotkey)
        try c.encode(uiLanguage, forKey: .uiLanguage)
        try c.encode(appearanceMode, forKey: .appearanceMode)
        try stored.encode(to: encoder, key: SecretBox.key)
    }

    static var fileURL: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Application Support")
        return base.appendingPathComponent("EV", isDirectory: true).appendingPathComponent("config.json")
    }

    static var backupFileURL: URL {
        fileURL.deletingLastPathComponent().appendingPathComponent("config.json.bak")
    }

    static func load() -> EnViMenuConfig {
        if let data = try? Data(contentsOf: fileURL),
           !data.isEmpty,
           let decoded = try? JSONDecoder().decode(EnViMenuConfig.self, from: data) {
            return decoded
        }
        // Auto-recover from config.json.bak if primary config.json was corrupted / 0-byte on power loss
        if let bakData = try? Data(contentsOf: backupFileURL),
           !bakData.isEmpty,
           let recovered = try? JSONDecoder().decode(EnViMenuConfig.self, from: bakData) {
            return recovered
        }
        return EnViMenuConfig()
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
                    // Bản cũ còn để chữ thường thì không giữ lại, nếu không mã hóa tệp chính cũng như không.
                    let backup = StoredPrivateSettings.isPlain(prev) ? data : prev
                    try? backup.write(to: Self.backupFileURL, options: .atomic)
                    try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: Self.backupFileURL.path)
                }
                try? data.write(to: Self.fileURL, options: .atomic)
                // Enforce owner-only 0600 permissions for local privacy (macros & app list)
                try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: Self.fileURL.path)
            }
        }
    }
}

/// Khóa cho mượn ưu tiên: luồng chính giữ khóa lúc máy quá tải thì được đẩy lên bằng luồng bắt phím.
/// NSLock không có tính chất này.
final class PriorityLock {
    private let raw: os_unfair_lock_t = {
        let pointer = os_unfair_lock_t.allocate(capacity: 1)
        pointer.initialize(to: os_unfair_lock())
        return pointer
    }()

    func lock() { os_unfair_lock_lock(raw) }
    func unlock() { os_unfair_lock_unlock(raw) }

    deinit {
        raw.deinitialize(count: 1)
        raw.deallocate()
    }
}

final class EnViMenuBarAppDelegate: NSObject, NSApplicationDelegate {
    private enum ToggleHotkeyKind: UInt8 {
        case ctrlShift = 0
        case optZ = 1
        case ctrlShiftE = 2
        case cmdShiftE = 3
        case ctrlOptE = 4

        static func from(_ raw: String) -> ToggleHotkeyKind {
            switch raw {
            case "opt+z": return .optZ
            case "ctrl+shift+e": return .ctrlShiftE
            case "cmd+shift+e": return .cmdShiftE
            case "ctrl+opt+e": return .ctrlOptE
            default: return .ctrlShift
            }
        }
    }

    private struct TapStateSnapshot {
        var vietnameseEnabled: Bool = true
        /// Đang ở tiếng Anh nhưng người dùng muốn gõ tắt vẫn chạy.
        var macrosOnly: Bool = false
        var toggleHotkeyKind: ToggleHotkeyKind = .ctrlShift
        var remoteMode: UInt8 = 0
        var activeBundleId: String = ""
        var isBypassApp: Bool = false
        var isBrowser: Bool = false
        var isRemoteBrowser: Bool = false
        var isNativeRemote: Bool = false
        var isLowPower: Bool = false
        var isMacBuiltinVnActive: Bool = false
        var ctrlShiftResetGen: UInt64 = 0
        var focusEpoch: UInt64 = 0
    }

    private var statusItem: NSStatusItem?
    private var handle: OpaquePointer?
    private let engineLock = PriorityLock()
    private let tapStateLock = PriorityLock()
    /// Bộ nghe phụ: thấy phím lọt qua lúc bộ bắt phím chính bị macOS ngắt.
    private var listenTap: CFMachPort?
    private var tapState = TapStateSnapshot()
    /// Ô đang gõ có gợi ý tự điền hay không; dò ở đầu mỗi từ, đọc / ghi dưới `tapStateLock`.
    private var suggestionField = SuggestionField.none
    private var suggestionElement: AXUIElement?
    private var rivals: [NSRunningApplication] = []
    private var rivalQuits: [String: [Date]] = [:]
    /// Đã bảo thoát, đang chờ: không tính thêm lượt cho cùng một tiến trình.
    private var quittingRivals: Set<pid_t> = []
    private var watchdogTicks = 0
    private var deliveryWatch = KeyDeliveryWatch()
    /// Mọi phím tap nhận được, kể cả phím sẽ cho đi thẳng. Giữ bởi `tapStateLock`.
    private var keysDelivered: UInt64 = 0
    /// App đang giữ bàn phím quá lâu; rỗng là không có.
    private var keyboardHolder = ""
    private var lastDeliveryNote = ""
    /// App vừa ở trước mặt; khóa bàn phím phát hiện lúc chuyển app là do app này.
    private var frontPid: pid_t = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
    private let suggestionQueue = DispatchQueue(label: "io.github.npst6.ev.suggestion", qos: .userInteractive)
    /// Chỉ luồng bắt phím dùng.
    private var typingWord = false
    private var probedGen: UInt64 = 0
    private var tapThread: Thread?
    private var tapRunLoop: CFRunLoop?
    private var latencyActivity: NSObjectProtocol?
    private var cachedBadgeImages: [String: NSImage] = [:]
    private var config: EnViMenuConfig = EnViMenuConfig.load()
    private var eventTap: CFMachPort?
    private var runLoopSource: CFRunLoopSource?
    private var eventSource: CGEventSource?
    private var watchdogTimer: Timer?
    /// Chỉ luồng bắt phím đọc / ghi hai mốc này.
    private var callbackStart: UInt64 = 0
    private var lastSlowLog: UInt64 = 0
    /// Bộ lõi phụ chỉ để giữ mã và từ điển nằm trong RAM; không bao giờ nhận phím thật.
    private var warmHandle: OpaquePointer?
    /// App người dùng đang gõ (bỏ qua cửa sổ của EnVi).
    private var typingBundleId = ""
    private var wasTrusted = true
    /// Người dùng vừa tự bấm kiểm tra / cài: kết quả phải hiện ra kể cả khi cửa sổ cài đặt đóng.
    private var updateNeedsAnswer = false
    /// Mốc sớm nhất được tự thử cài lại nếu lần trước lỗi mạng (tránh khóa vĩnh viễn một bản).
    private var autoRetryAfter = Date.distantPast
    private var autoUpdateTimer: Timer?
    private var prefsWindow: EnViPreferencesWindowController?
    private var activeBundleId: String = ""
    private let launchTime = Date()
    private var isRemoteBrowserCached: Bool = false
    private var isNativeRemoteCached: Bool = false
    private var isBrowserCached: Bool = false
    private var isBypassAppCached: Bool = false
    private var isLowPowerCached: Bool = ProcessInfo.processInfo.isLowPowerModeEnabled
    private var isMacBuiltinVnCached: Bool = false
    private var activeRemoteHostTitle: String = ""
    private var knownRemoteTitles: Set<String> = []
    private var lastLocalTab = (key: "", at: Date.distantPast)
    private var lastRemoteCheck = Date.distantPast
    /// Hai số đếm này do `engineLock` giữ.
    private var recallRequest: UInt64 = 0
    private var keysSeen: UInt64 = 0
    /// Esc, Home, End, Page Up / Down, xóa tới, bốn mũi tên.
    private static let caretKeys: Set<UInt16> = [53, 115, 119, 116, 121, 117, 123, 124, 125, 126]
    private var axObserver: AXObserver?
    private var axObservedPid: pid_t = 0
    private var axObservedWindow: AXUIElement?
    private var mouseMonitor: Any?
    private var ownMouseMonitor: Any?
    private var pendingCtrlShiftToggle = false
    private var lastCtrlShiftResetGen: UInt64 = 0
    private var ctrlShiftResetGen: UInt64 = 0
    private var currentFocusEpoch: UInt64 = 0
    private let remoteCheckQueue = DispatchQueue(label: "io.github.npst6.ev.remote-check", qos: .userInteractive)
    private var ctrlShiftDownAt: TimeInterval = 0
    private let eventLogQueue = DispatchQueue(label: "io.github.npst6.ev.event-log", qos: .utility)
    private var isCheckingUpdates: Bool = false
    private var isUpdating: Bool = false
    private var pendingUpdateTag: String = ""
    private static let macDmgName = "EnVi-macos-arm64.dmg"

    private static let reopenNotification = Notification.Name("io.github.npst6.EV.openPreferences")

    func applicationDidFinishLaunching(_ notification: Notification) {
        // Single-instance guard: if EnVi is already running, tell it to open Settings immediately (<15ms) and exit.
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
            guard let self = self, Date().timeIntervalSince(self.launchTime) > 3.0 else { return }
            self.openPreferences()
        }
        // Disable macOS App Nap without forcing P-cores (runs smoothly on low-power E-cores)
        self.latencyActivity = ProcessInfo.processInfo.beginActivity(
            options: [.userInitiatedAllowingIdleSystemSleep],
            reason: "Real-time Vietnamese IME keystroke processing"
        )
        self.eventSource = CGEventSource(stateID: .privateState)
        let h = envi_mac_new(config.method, config.modernTone)
        if let h = h {
            envi_mac_set_legacy_mode(h, 1)
            envi_mac_set_smart_restore(h, config.smartRestore ? 1 : 0)
            envi_mac_set_auto_correct(h, config.autoCorrect ? 1 : 0)
            envi_mac_set_auto_capitalize(h, config.autoCapitalize ? 1 : 0)
            envi_mac_set_quick_typing(h, config.quickTyping ? 1 : 0)
            envi_mac_set_w_standalone_u_horn(h, config.wStandaloneUHorn ? 1 : 0)
            envi_mac_set_remote_policy(h, config.remoteMode)
            self.handle = h
            if config.macroEnabled {
                loadMacrosIntoEngine()
            }
        }

        EnViL10n.applyAppearance(config.appearanceMode)
        // Session-only remote tab memory: clear any legacy persisted titles that could have
        // poisoned normal websites (e.g. Google Workspace / Search / ChatGPT) in older builds.
        knownRemoteTitles = []
        if !config.knownRemoteHosts.isEmpty {
            config.knownRemoteHosts = []
            config.save()
        }
        refreshMacInputSourceState()
        DistributedNotificationCenter.default().addObserver(
            forName: Notification.Name(kTISNotifySelectedKeyboardInputSourceChanged as String),
            object: nil,
            queue: .main
        ) { [weak self] _ in
            self?.refreshMacInputSourceState()
        }
        publishTapState()
        setupStatusBar()
        let savedConfig = try? Data(contentsOf: EnViMenuConfig.fileURL)
        // Tệp của bản cũ còn để gõ tắt dạng chữ thường: ghi lại ngay để mã hóa, không chờ người dùng đổi cài đặt.
        if savedConfig.map(StoredPrivateSettings.isPlain) ?? true {
            config.save()
        }
        // Chỉ bản đã cài mới tự đăng ký; bản dựng thử chạy ở chỗ khác thì không.
        if config.launchAtLogin, !isLaunchAtLoginEnabled(), Bundle.main.bundlePath == "/Applications/EnVi.app" {
            setLaunchAtLogin(true)
        }
        // Bộ cài luôn đăng ký khởi động: người dùng đã tắt thì phải gỡ lại.
        if !config.launchAtLogin, isLaunchAtLoginEnabled() { setLaunchAtLogin(false) }
        observeAppFocus()
        startEventTap(promptIfUntrusted: true)
        // Always-on silent background auto-update: check 5s after launch and every 30 minutes
        // (with 3-minute coalesced tolerance = 0.0% idle CPU, TLS 1.2, bản tải về luôn phải đúng chữ ký).
        config.autoUpdate = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 5.0) { [weak self] in
            self?.checkForUpdates(silent: true)
        }
        autoUpdateTimer?.invalidate()
        let updTimer = Timer.scheduledTimer(withTimeInterval: 1_800, repeats: true) { [weak self] _ in
            self?.checkForUpdates(silent: true)
        }
        updTimer.tolerance = 180
        autoUpdateTimer = updTimer
        // Reclaim one-time AppKit/CoreText startup scratch pages back to macOS after launch settles
        DispatchQueue.main.asyncAfter(deadline: .now() + 3.0) {
            malloc_zone_pressure_relief(nil, 0)
        }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        // Stay quiet in the menu bar on initial launch, install, reinstall, or update;
        // only open Settings when user explicitly reopens EnVi after it is already running.
        guard Date().timeIntervalSince(launchTime) > 3.0 else {
            return false
        }
        openPreferences()
        return true
    }

    func applicationWillTerminate(_ notification: Notification) {
        if let act = latencyActivity {
            ProcessInfo.processInfo.endActivity(act)
            latencyActivity = nil
        }
        watchdogTimer?.invalidate()
        watchdogTimer = nil
        [mouseMonitor, ownMouseMonitor].compactMap { $0 }.forEach(NSEvent.removeMonitor)
        if let tap = eventTap {
            CGEvent.tapEnable(tap: tap, enable: false)
        }
        if let tap = listenTap {
            CGEvent.tapEnable(tap: tap, enable: false)
        }
        if let rl = tapRunLoop {
            CFRunLoopStop(rl)
            tapRunLoop = nil
        }
        engineLock.lock()
        if let h = handle {
            envi_mac_free(h)
            handle = nil
        }
        engineLock.unlock()
    }

    private func setupStatusBar() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        self.statusItem = item
        updateStatusIcon()
        rebuildMenu()
    }

    private func makeStatusBarBadge(vietnamese: Bool) -> NSImage {
        let cacheKey = "\(vietnamese ? "V" : "E")-\(config.badgeStyle)"
        if let cached = cachedBadgeImages[cacheKey] {
            return cached
        }
        let size = NSSize(width: 18, height: 22)
        let letter = vietnamese ? "V" : "E"
        let font = NSFont.systemFont(ofSize: 20.0, weight: .heavy)
        let fgColor: NSColor
        let isTemplate: Bool
        if config.badgeStyle == 1 {
            // Same clean, full-size glyph as monochrome — tinted with crisp V/E colors, no boxy pill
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
        cachedBadgeImages[cacheKey] = img
        return img
    }

    private func makeWarningStatusBadge() -> NSImage {
        if let cached = cachedBadgeImages["WARN"] {
            return cached
        }
        let size = NSSize(width: 20, height: 22)
        let img = NSImage(size: size, flipped: false) { rect in
            let attrStr = NSAttributedString(string: "⚠", attributes: [
                .font: NSFont.systemFont(ofSize: 17.0, weight: .bold),
                .foregroundColor: NSColor.systemOrange,
            ])
            let textSize = attrStr.size()
            let origin = NSPoint(
                x: (rect.width - textSize.width) / 2.0,
                y: (rect.height - textSize.height) / 2.0 - 0.5
            )
            attrStr.draw(at: origin)
            return true
        }
        img.isTemplate = false
        cachedBadgeImages["WARN"] = img
        return img
    }

    private func updateStatusIcon() {
        guard let btn = statusItem?.button else { return }
        btn.title = ""
        btn.attributedTitle = NSAttributedString(string: "")
        let lang = config.uiLanguage
        if eventTap == nil || !wasTrusted {
            btn.image = makeWarningStatusBadge()
            btn.imagePosition = .imageOnly
            btn.toolTip = EnViL10n.t(
                lang,
                vi: "EnVi: Thiếu quyền Trợ năng (bấm để cấp quyền)",
                en: "EnVi: Missing Accessibility Permission (click to grant)"
            )
            return
        }
        if !keyboardHolder.isEmpty {
            btn.image = makeWarningStatusBadge()
            btn.imagePosition = .imageOnly
            btn.toolTip = keyboardHeldText
            return
        }
        btn.image = makeStatusBarBadge(vietnamese: config.vietnameseEnabled)
        btn.imagePosition = .imageOnly
        let hk: String
        switch config.toggleHotkey {
        case "opt+z": hk = "Option+Z"
        case "ctrl+shift+e": hk = "Ctrl+Shift+E"
        case "cmd+shift+e": hk = "Cmd+Shift+E"
        case "ctrl+opt+e": hk = "Ctrl+Option+E"
        default: hk = "Ctrl+Shift"
        }
        btn.toolTip = config.vietnameseEnabled
            ? EnViL10n.t(lang, vi: "EnVi: Tiếng Việt (\(hk) để đổi)", en: "EnVi: Vietnamese (\(hk) to toggle)")
            : EnViL10n.t(lang, vi: "EnVi: Tiếng Anh (\(hk) để đổi)", en: "EnVi: English (\(hk) to toggle)")
    }

    private var keyboardHeldText: String {
        EnViL10n.t(
            config.uiLanguage,
            vi: "Bàn phím bị khóa nên chưa gõ được tiếng Việt",
            en: "The keyboard is locked, so Vietnamese typing is paused"
        )
    }

    private var keyboardHeldHint: String {
        EnViL10n.t(
            config.uiLanguage,
            vi: "Có thể do \(keyboardHolder) còn mở ô mật khẩu. Bấm để mở \(keyboardHolder)",
            en: "\(keyboardHolder) may still have a password field open. Click to open \(keyboardHolder)"
        )
    }

    /// Chỉ app đã bật mới nhả được khóa, EnVi không tắt thay được (thử 25/12/2026): đưa người dùng về đúng app đó.
    @objc private func openKeyboardHolder() {
        guard let pid = deliveryWatch.lockStarter else { return }
        NSRunningApplication(processIdentifier: pid)?.activate(options: [])
    }

    @discardableResult
    private func checkKeyboardLock() -> KeyDeliveryWatch.LockChange {
        let change = deliveryWatch.noteLock(isOn: IsSecureEventInputEnabled(), front: frontPid)
        switch change {
        case .none: break
        case .began: logEvent("khoa-ban-phim-bat-\(KeyDeliveryWatch.appName(frontPid))")
        case .ended: logEvent("khoa-ban-phim-nha")
        }
        return change
    }

    /// Chạy mỗi nhịp canh 3 giây trên luồng chính.
    private func checkKeyDelivery() {
        tapStateLock.lock()
        let seen = keysDelivered
        tapStateLock.unlock()
        // Khóa vừa nhả thì phím hụt là của lúc còn khóa; nối lại bộ bắt phím chỉ cắt ngang chữ đang gõ.
        let wasReleased = checkKeyboardLock() == .ended
        let starter = deliveryWatch.lockStarter ?? (wasReleased ? frontPid : nil)
        let isLeaked = starter != nil && starter != frontPid && !KeyDeliveryWatch.isPasswordFocused(in: frontPid)
        let verdict = deliveryWatch.check(
            system: KeyDeliveryWatch.systemKeyCount(), seen: seen, secureOwner: starter, isLeaked: isLeaked
        )
        var note = ""
        var holder = ""
        switch verdict {
        case .fine:
            break
        case .reconnect(let rebuild):
            note = rebuild ? "phim-khong-toi-dung-lai" : "phim-khong-toi-bat-lai"
            reconnectTap(rebuild: rebuild)
        case .heldBy(let pid, let warn):
            if warn { holder = KeyDeliveryWatch.appName(pid) }
        }
        if !note.isEmpty, note != lastDeliveryNote { logEvent(note) }
        lastDeliveryNote = note
        if holder != keyboardHolder {
            keyboardHolder = holder
            updateStatusIcon()
            rebuildMenu()
        }
    }

    private func reconnectTap(rebuild: Bool) {
        guard let tap = eventTap, wasTrusted else { return }
        // Phím đã lọt không qua bộ lõi: quên từ dở để không sửa nhầm chữ.
        notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemoteBrowserCached)
        guard rebuild else {
            CGEvent.tapEnable(tap: tap, enable: false)
            CGEvent.tapEnable(tap: tap, enable: true)
            return
        }
        CFMachPortInvalidate(tap)
        if let listen = listenTap { CFMachPortInvalidate(listen) }
        listenTap = nil
        eventTap = nil
        // Luồng cũ dừng hẳn, kéo theo bộ hẹn giờ của nó.
        if let loop = tapRunLoop { CFRunLoopStop(loop) }
        startEventTap(promptIfUntrusted: false)
    }

    private func rebuildMenu() {
        let menu = NSMenu(title: "EnVi")
        let lang = config.uiLanguage

        if !pendingUpdateTag.isEmpty {
            let updItem = NSMenuItem(
                title: isUpdating
                    ? EnViL10n.t(lang, vi: "Đang cập nhật lên \(pendingUpdateTag)…", en: "Updating to \(pendingUpdateTag)…")
                    : EnViL10n.t(lang, vi: "⬆ Cập nhật lên \(pendingUpdateTag)", en: "⬆ Update to \(pendingUpdateTag)"),
                action: #selector(installPendingUpdate),
                keyEquivalent: ""
            )
            updItem.target = self
            updItem.isEnabled = !isUpdating
            menu.addItem(updItem)
            menu.addItem(NSMenuItem.separator())
        }
        let toggleItem = NSMenuItem(
            title: config.vietnameseEnabled
                ? EnViL10n.t(lang, vi: "Tiếng Việt [V]", en: "Vietnamese [V]")
                : EnViL10n.t(lang, vi: "Tiếng Anh [E]", en: "English [E]"),
            action: #selector(toggleVietnamese),
            keyEquivalent: ""
        )
        toggleItem.target = self
        toggleItem.state = config.vietnameseEnabled ? .on : .off
        menu.addItem(toggleItem)

        if !AXIsProcessTrusted() {
            let axItem = NSMenuItem(
                title: EnViL10n.t(lang, vi: "⚠ Cấp quyền Trợ năng (Accessibility)…", en: "⚠ Grant Accessibility Permission…"),
                action: #selector(openAccessibilitySettings),
                keyEquivalent: ""
            )
            axItem.target = self
            menu.addItem(axItem)
        }

        if !keyboardHolder.isEmpty {
            let heldItem = NSMenuItem(title: "⚠ \(keyboardHeldText)", action: #selector(openKeyboardHolder), keyEquivalent: "")
            heldItem.toolTip = keyboardHeldHint
            heldItem.target = self
            menu.addItem(heldItem)
        }

        if !rivals.isEmpty {
            let rivalItem = NSMenuItem(
                title: EnViL10n.t(lang, vi: "⚠ Tắt \(rivalNames) (đang gõ chồng)", en: "⚠ Quit \(rivalNames) (also typing)"),
                action: #selector(quitRivalsFromMenu),
                keyEquivalent: ""
            )
            rivalItem.target = self
            menu.addItem(rivalItem)
        }

        menu.addItem(NSMenuItem.separator())

        let methodNames = ["Telex", "VNI", "VIQR"]
        let curMethodName = methodNames[Int(min(config.method, 2))]
        let methodParent = NSMenuItem(
            title: EnViL10n.t(lang, vi: "Kiểu gõ: \(curMethodName)", en: "Input Method: \(curMethodName)"),
            action: nil,
            keyEquivalent: ""
        )
        let methodSub = NSMenu(title: EnViL10n.t(lang, vi: "Kiểu gõ", en: "Input Method"))

        let telexItem = NSMenuItem(title: EnViL10n.t(lang, vi: "Telex (mở rộng)", en: "Telex (Extended)"), action: #selector(selectTelex), keyEquivalent: "")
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

        // Full Clipboard text toolkit (100% parity with Windows via shared Rust `core_ime`)
        let clipParent = NSMenuItem(
            title: EnViL10n.t(lang, vi: "Chuyển mã, đổi chữ", en: "Convert Text"),
            action: nil,
            keyEquivalent: ""
        )
        let clipSub = NSMenu(title: EnViL10n.t(lang, vi: "Chuyển mã, đổi chữ", en: "Convert Text"))
        let encItems: [(String, Int)] = [
            ("Unicode → TCVN3 (ABC)", 0),
            ("TCVN3 (ABC) → Unicode", 1),
            ("Unicode → VNI Windows", 2),
            ("VNI Windows → Unicode", 3),
        ]
        for (title, tag) in encItems {
            let it = NSMenuItem(title: title, action: #selector(transformClipboard(_:)), keyEquivalent: "")
            it.target = self
            it.tag = tag
            clipSub.addItem(it)
        }
        clipSub.addItem(NSMenuItem.separator())
        let caseItems: [(String, Int)] = [
            (EnViL10n.t(lang, vi: "Loại bỏ dấu tiếng Việt", en: "Strip Vietnamese Diacritics"), 4),
            (EnViL10n.t(lang, vi: "CHUYỂN SANG CHỮ HOA", en: "UPPERCASE"), 5),
            (EnViL10n.t(lang, vi: "chuyển sang chữ thường", en: "lowercase"), 6),
            (EnViL10n.t(lang, vi: "Viết Hoa Chữ Cái Đầu", en: "Title Case"), 7),
            (EnViL10n.t(lang, vi: "Đảo chữ HOA ↔ thường", en: "Invert Case"), 8),
        ]
        for (title, tag) in caseItems {
            let it = NSMenuItem(title: title, action: #selector(transformClipboard(_:)), keyEquivalent: "")
            it.target = self
            it.tag = tag
            clipSub.addItem(it)
        }
        clipParent.submenu = clipSub
        menu.addItem(clipParent)

        let prefsItem = NSMenuItem(title: EnViL10n.t(lang, vi: "Cài đặt EnVi…", en: "EnVi Settings…"), action: #selector(openPreferences), keyEquivalent: ",")
        prefsItem.target = self
        menu.addItem(prefsItem)

        menu.addItem(NSMenuItem.separator())

        let quitItem = NSMenuItem(title: EnViL10n.t(lang, vi: "Thoát EnVi", en: "Quit EnVi"), action: #selector(quitApp), keyEquivalent: "q")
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
            self?.checkKeyboardLock()
            self?.frontPid = app?.processIdentifier ?? 0
            self?.syncFocus(bundleId: app?.bundleIdentifier ?? "")
        }
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didWakeNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            guard let self = self else { return }
            self.ctrlShiftResetGen &+= 1
            // Đọc lại ứng dụng đang đứng trước thực tế sau khi thức dậy, không dùng bundleId cũ.
            let frontId = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? self.activeBundleId
            self.syncFocus(bundleId: frontId)
        }
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.sessionDidBecomeActiveNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            guard let self = self else { return }
            self.ctrlShiftResetGen &+= 1
            let frontId = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? self.activeBundleId
            self.syncFocus(bundleId: frontId)
        }
        NotificationCenter.default.addObserver(
            forName: NSNotification.Name.NSProcessInfoPowerStateDidChange,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            guard let self = self else { return }
            self.isLowPowerCached = ProcessInfo.processInfo.isLowPowerModeEnabled
            self.publishTapState()
        }
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didLaunchApplicationNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            // Chờ app mới mở kịp đăng ký bắt phím.
            DispatchQueue.main.asyncAfter(deadline: .now() + 2.0) { self?.checkRivals() }
        }
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didTerminateApplicationNotification,
            object: nil,
            queue: .main
        ) { [weak self] note in
            let app = note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
            guard let self = self, let pid = app?.processIdentifier, self.quittingRivals.remove(pid) != nil else { return }
            // Từ đang gõ dở đã bị hai bên cùng sửa: quên đi để không sửa nhầm chữ.
            self.notifyRustFocus(bundleId: self.activeBundleId, isRemoteBrowser: self.isRemoteBrowserCached)
            self.checkRivals()
        }
        let clicks: NSEvent.EventTypeMask = [.leftMouseDown, .rightMouseDown, .leftMouseUp]
        mouseMonitor = NSEvent.addGlobalMonitorForEvents(matching: clicks) { [weak self] event in
            // Nhả chuột mới biết là đặt con trỏ hay bôi đen.
            if event.type == .leftMouseUp { self?.recallTextSoon() } else { self?.caretMayHaveMoved() }
        }
        // Bộ nghe toàn cục không thấy chuột bấm trong cửa sổ của chính EnVi.
        ownMouseMonitor = NSEvent.addLocalMonitorForEvents(matching: clicks) { [weak self] event in
            if event.type != .leftMouseUp { self?.caretMayHaveMoved() }
            return event
        }
    }

    /// Hủy lần bấm Ctrl+Shift dở (Ctrl+Shift+Click không phải chuyển V/E) và quên từ đang gõ.
    private func caretMayHaveMoved() {
        ctrlShiftResetGen &+= 1
        publishTapState()
        notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemoteBrowserCached)
    }

    private var rivalNames: String {
        rivals.map { $0.localizedName ?? "?" }.joined(separator: ", ")
    }

    private func checkRivals() {
        let found = RivalInputMethod.running(ownId: Bundle.main.bundleIdentifier ?? "")
        if found.map(\.processIdentifier) != rivals.map(\.processIdentifier) {
            rivals = found
            rebuildMenu()
        }
        guard config.quitRivals else { return }
        for app in found where !quittingRivals.contains(app.processIdentifier) {
            let id = app.bundleIdentifier ?? ""
            let previous = rivalQuits[id, default: []]
            guard RivalInputMethod.mayQuit(previous: previous, now: Date()) else { continue }
            rivalQuits[id] = previous.suffix(RivalInputMethod.maxQuits) + [Date()]
            quitRival(app)
        }
    }

    /// Xin thoát trước để bộ gõ kia kịp lưu cài đặt của nó; không chịu thoát mới ép tắt.
    private func quitRival(_ app: NSRunningApplication) {
        logEvent("tat-bo-go-khac")
        quittingRivals.insert(app.processIdentifier)
        app.terminate()
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.0) { [weak self] in
            guard !app.isTerminated else { return }
            self?.logEvent("ep-tat-bo-go-khac")
            app.forceTerminate()
        }
    }

    @objc private func quitRivalsFromMenu() {
        rivals.forEach(quitRival)
    }

    private func syncFocus(bundleId: String) {
        // Ensure CGEventTap is immediately enabled on every app switch (0ms recovery from any OS disable)
        if let tap = eventTap, !CGEvent.tapIsEnabled(tap: tap) {
            CGEvent.tapEnable(tap: tap, enable: true)
        }
        // Lỡ mất thông báo đổi nguồn nhập thì cờ "nhường bộ gõ macOS" kẹt: đọc lại mỗi lần đổi app.
        refreshMacInputSourceState()
        let switchedApp = (bundleId != activeBundleId)
        activeBundleId = bundleId
        isBrowserCached = isBrowserBundle(bundleId)
        isNativeRemoteCached = isNativeRemoteBundle(bundleId)
        isBypassAppCached = config.bypassApps.contains { $0.caseInsensitiveCompare(bundleId) == .orderedSame }
        ctrlShiftResetGen &+= 1
        // Cửa sổ cài đặt của chính EnVi không phải nơi gõ: giữ trạng thái và nhớ app đứng trước nó.
        let isOwnWindow = bundleId == Bundle.main.bundleIdentifier
        if !bundleId.isEmpty, !isOwnWindow { typingBundleId = bundleId }
        if switchedApp, !bundleId.isEmpty, !isOwnWindow {
            // App chưa được nhớ về tiếng Việt, không giữ trạng thái của app trước (24/12).
            let enabled = config.appInputStates[bundleId] ?? true
            if config.vietnameseEnabled != enabled {
                config.vietnameseEnabled = enabled
                prefsWindow?.syncLiveState(enabled: enabled, method: config.method)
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
                isRemoteBrowserCached = fastHit
                activeRemoteHostTitle = fastHit ? fastTitle : ""
            }
            refreshRemoteBrowserAsync()
        }
        attachBrowserTitleObserverIfNeeded(bundleId: bundleId)
        publishTapState()
        notifyRustFocus(bundleId: bundleId, isRemoteBrowser: isRemoteBrowserCached)
        recallTextSoon()
    }

    /// Xuất bản bản chụp bất biến các cờ UI/focus để luồng bắt phím `tapThread` đọc an toàn dưới khóa
    /// (loại bỏ hoàn toàn tranh chấp dữ liệu String/Dictionary giữa luồng chính và `tapThread`).
    private func publishTapState() {
        tapStateLock.lock()
        let snap = TapStateSnapshot(
            vietnameseEnabled: config.vietnameseEnabled,
            macrosOnly: !config.vietnameseEnabled && config.macroInEnglish && config.macroEnabled && !config.macros.isEmpty,
            toggleHotkeyKind: ToggleHotkeyKind.from(config.toggleHotkey),
            remoteMode: config.remoteMode == 1 ? 1 : 0,
            activeBundleId: activeBundleId,
            isBypassApp: isBypassAppCached,
            isBrowser: isBrowserCached,
            isRemoteBrowser: isRemoteBrowserCached,
            isNativeRemote: isNativeRemoteCached,
            isLowPower: isLowPowerCached,
            isMacBuiltinVnActive: isMacBuiltinVnCached,
            ctrlShiftResetGen: ctrlShiftResetGen,
            focusEpoch: currentFocusEpoch
        )
        tapState = snap
        tapStateLock.unlock()
        engineLock.lock()
        if let h = handle { envi_mac_set_macros_only(h, snap.macrosOnly ? 1 : 0) }
        engineLock.unlock()
    }

    private func readTapState() -> TapStateSnapshot {
        tapStateLock.lock()
        let snap = tapState
        tapStateLock.unlock()
        return snap
    }

    /// Kiểm tra bộ gõ tiếng Việt có sẵn của macOS (`com.apple.inputmethod.VietnameseIM*`) có đang bật không
    /// để EnVi tự động nhường (`PassThrough` 0 µs), tránh xung đột ngay trên máy.
    private func refreshMacInputSourceState() {
        var builtinVn = false
        if let src = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue(),
           let ptr = TISGetInputSourceProperty(src, kTISPropertyInputSourceID) {
            let sid = Unmanaged<CFString>.fromOpaque(ptr).takeUnretainedValue() as String
            builtinVn = sid.localizedCaseInsensitiveContains("Vietnamese")
        }
        if isMacBuiltinVnCached != builtinVn {
            isMacBuiltinVnCached = builtinVn
            logEvent(builtinVn ? "nhuong-bo-go-macos" : "het-nhuong-bo-go-macos")
            publishTapState()
            notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemoteBrowserCached)
        }
    }

    /// Kiểm tra siêu nhanh (<0,2 ms) theo tiêu đề cửa sổ để ngay phím đầu tiên sau khi chuyển sang
    /// cửa sổ điều khiển từ xa đã biết (vd `B660M`) được bảo vệ trước khi luồng quét URL chạy xong.
    private func quickCheckBrowserTitle(pid: pid_t) -> (Bool, String) {
        let appElem = AXUIElementCreateApplication(pid)
        // Strict 50ms IPC cap: a frozen/beachballing Chrome can NEVER hang EnVi's main thread or CGEventTap.
        AXUIElementSetMessagingTimeout(appElem, 0.05)
        var winObj: CFTypeRef?
        guard AXUIElementCopyAttributeValue(appElem, kAXFocusedWindowAttribute as CFString, &winObj) == .success,
              let winRef = winObj,
              CFGetTypeID(winRef) == AXUIElementGetTypeID() else {
            return (false, "")
        }
        let winElem = unsafeBitCast(winRef, to: AXUIElement.self)
        let title = (extractAXString(winElem, attr: kAXTitleAttribute as String) ?? "")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let baseTitle = Self.stripBrowserSuffix(title)
        if !title.isEmpty && (knownRemoteTitles.contains(title) || knownRemoteTitles.contains(baseTitle) || RemoteTab.isRemote(title: title)) {
            return (true, baseTitle)
        }
        return (false, baseTitle)
    }

    private func effectiveRemoteMode() -> UInt8 {
        // 0 = PassThroughToRemote (default: yield to remote IME), 1 = LocalSafeCommit (compose locally for remote hosts without VN IME)
        return config.remoteMode == 1 ? 1 : 0
    }

    /// Con trỏ vừa nhảy chỗ: chờ app dời xong rồi đọc chữ trước nó cho bộ lõi. Đọc hai lần phải giống
    /// nhau (app chậm còn báo chỗ cũ), và bỏ nếu trong lúc đó đã có phím mới.
    private func recallTextSoon() {
        let snap = readTapState()
        guard snap.vietnameseEnabled, !snap.isBypassApp, !snap.isMacBuiltinVnActive, !snap.isRemoteBrowser,
              !snap.isNativeRemote, CaretContext.isReadable(snap.activeBundleId) else { return }
        engineLock.lock()
        recallRequest &+= 1
        let (request, keys) = (recallRequest, keysSeen)
        engineLock.unlock()
        let isCurrent: () -> Bool = { [weak self] in
            guard let self = self else { return false }
            self.engineLock.lock()
            defer { self.engineLock.unlock() }
            return self.recallRequest == request && self.keysSeen == keys
        }
        suggestionQueue.asyncAfter(deadline: .now() + 0.06) { [weak self] in
            guard isCurrent(), let first = CaretContext.textBeforeCaret() else { return }
            self?.suggestionQueue.asyncAfter(deadline: .now() + 0.05) {
                guard isCurrent(), CaretContext.textBeforeCaret() == first, let self = self else { return }
                self.engineLock.lock()
                defer { self.engineLock.unlock() }
                guard self.recallRequest == request, self.keysSeen == keys, let h = self.handle else { return }
                first.withCString { envi_mac_recall_text(h, $0) }
            }
        }
    }

    private func notifyRustFocus(bundleId: String, isRemoteBrowser: Bool) {
        var newEpoch: UInt64 = 0
        engineLock.lock()
        // Bộ lõi vừa quên: lần đọc đang dở là của chỗ cũ.
        recallRequest &+= 1
        if let h = handle {
            envi_mac_set_remote_policy(h, effectiveRemoteMode())
            let effectiveBundle = isRemoteBrowser ? "com.google.Chrome.remotedesktop" : bundleId
            effectiveBundle.withCString { bPtr in
                "CGEventTap".withCString { cPtr in
                    newEpoch = envi_mac_focus_changed(h, bPtr, cPtr)
                }
            }
        }
        engineLock.unlock()
        if newEpoch != 0 {
            tapStateLock.lock()
            currentFocusEpoch = newEpoch
            tapState.focusEpoch = newEpoch
            tapStateLock.unlock()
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
            "com.coccoc.coccoc",
        ]
        if exact.contains(lower) {
            return true
        }
        // Catch Chrome/Brave/Edge installed Web Apps / PWAs (e.g. Chrome Remote Desktop PWA: com.google.Chrome.app.*)
        return lower.hasPrefix("com.apple.safari.webapp")
            || lower == "com.apple.safaritechnologypreview"
            || lower.hasPrefix("com.google.chrome.app.")
            || lower.hasPrefix("com.brave.browser.app.")
            || lower.hasPrefix("com.microsoft.edgemac.app.")
    }

    private func refreshRemoteBrowserAsync(attempt: Int = 0, confirmed: Bool = false) {
        let bundle = activeBundleId
        let pid = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
        guard pid > 0, isBrowserBundle(bundle) else {
            isRemoteBrowserCached = false
            return
        }
        remoteCheckQueue.async { [weak self] in
            guard let self = self else { return }
            let (kind, title) = self.queryBrowserRemoteTab(pid: pid)
            DispatchQueue.main.async {
                guard self.activeBundleId == bundle else { return }
                if kind == .unknown {
                    // Giữ nguyên trạng thái đang có và hỏi lại, thưa dần.
                    guard attempt < 5 else { return }
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.3 * pow(2, Double(attempt))) {
                        self.refreshRemoteBrowserAsync(attempt: attempt + 1)
                    }
                    return
                }
                // Nhật ký 25/12: đang điều khiển từ xa mà trang báo "không phải" rồi "phải" trong một giây;
                // lúc đó cả hai máy cùng bỏ dấu, chữ dính và mất dấu. Rời phiên phải thấy hai lần liền.
                if kind == .local, self.isRemoteBrowserCached, !confirmed {
                    self.remoteCheckQueue.async { self.lastLocalTab = ("", .distantPast) }
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                        self.refreshRemoteBrowserAsync(confirmed: true)
                    }
                    return
                }
                self.setRemoteTab(kind == .remote, title: title)
            }
        }
    }

    private func setRemoteTab(_ isRemote: Bool, title: String) {
        let changed = isRemoteBrowserCached != isRemote || activeRemoteHostTitle != title
        if isRemoteBrowserCached != isRemote { logEvent(isRemote ? "dieu-khien-tu-xa" : "het-dieu-khien-tu-xa") }
        isRemoteBrowserCached = isRemote
        activeRemoteHostTitle = title
        publishTapState()
        if changed {
            notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemote)
            rebuildMenu()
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
            let delegate = Unmanaged<EnViMenuBarAppDelegate>.fromOpaque(refcon).takeUnretainedValue()
            if (notification as String) == (kAXFocusedWindowChangedNotification as String) {
                delegate.attachWindowTitleNotification(obs: obs, pid: delegate.axObservedPid)
            }
            // Instant (<0.2ms) sync check on title change so Cmd+Tab / tab click never drops the first word
            let (fastHit, fastTitle) = delegate.quickCheckBrowserTitle(pid: delegate.axObservedPid)
            if fastHit { delegate.setRemoteTab(true, title: fastTitle) }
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
        // Áp thời hạn AX cho mọi phần tử: trình duyệt đơ không được treo menu khi đọc tiêu đề.
        AXUIElementSetMessagingTimeout(AXUIElementCreateSystemWide(), 0.05)
        if promptIfUntrusted {
            if !AXIsProcessTrusted() {
                let opts = [kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true] as CFDictionary
                _ = AXIsProcessTrustedWithOptions(opts)
            }
            if !CGPreflightListenEventAccess() {
                _ = CGRequestListenEventAccess()
            }
        }

        let mask = CGEventMask(1 << CGEventType.keyDown.rawValue)
            | CGEventMask(1 << CGEventType.flagsChanged.rawValue)
        let refcon = Unmanaged.passUnretained(self).toOpaque()
        // Use `.cgAnnotatedSessionEventTap` so we capture BOTH physical Mac keyboard events AND
        // synthetic keystrokes injected at `kCGSessionEventTap` by Chrome Remote Desktop
        // (`remoting_me2me_host`), RustDesk, AnyDesk, TeamViewer, and VNC.
        guard let tap = CGEvent.tapCreate(
            tap: .cgAnnotatedSessionEventTap,
            place: .headInsertEventTap,
            options: .defaultTap,
            eventsOfInterest: mask,
            callback: { proxy, type, event, userInfo in
                guard let userInfo = userInfo else { return Unmanaged.passUnretained(event) }
                let delegate = Unmanaged<EnViMenuBarAppDelegate>.fromOpaque(userInfo).takeUnretainedValue()
                return delegate.handleCGEvent(proxy: proxy, type: type, event: event)
            },
            userInfo: refcon
        ) else {
            // Retry silently every 2s until user grants Accessibility permission
            self.updateStatusIcon()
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

        // Run CGEventTap on a dedicated user-interactive thread so AppKit UI, menu rebuilds,
        // or Accessibility IPC on the main thread can NEVER starve or time out keystroke capture.
        let thread = Thread { [weak self] in
            guard let self = self else { return }
            let rl = CFRunLoopGetCurrent()
            self.tapRunLoop = rl
            CFRunLoopAddSource(rl, source, .commonModes)
            CGEvent.tapEnable(tap: tap, enable: true)
            Self.makeThreadRealtime()
            self.startListenTap(on: rl)
            self.startKeepingWarm(on: rl)
            CFRunLoopRun()
        }
        thread.name = "io.github.npst6.ev.event-tap"
        thread.qualityOfService = .userInteractive
        self.tapThread = thread
        thread.start()

        // Fast-recovery coalesced watchdog (3s + 1s tolerance = 0.0% idle CPU, max 3s recovery
        // even if macOS silently disables the tap without sending `.tapDisabledByTimeout`).
        watchdogTimer?.invalidate()
        let wd = Timer.scheduledTimer(withTimeInterval: 3.0, repeats: true) { [weak self] _ in
            guard let self = self, let tap = self.eventTap else { return }
            self.watchdogTicks &+= 1
            // Bộ gõ khác có thể mở sẵn rồi mới được cấp quyền, nên thỉnh thoảng phải nhìn lại.
            if self.watchdogTicks % 10 == 1 { self.checkRivals() }
            self.checkKeyDelivery()
            self.installUpdateWhenIdle()
            let trusted = AXIsProcessTrusted()
            if trusted != self.wasTrusted {
                // Quyền bị thu hồi hoặc vừa cấp lại giữa chừng: cập nhật cả biểu tượng lẫn menu.
                self.wasTrusted = trusted
                self.updateStatusIcon()
                self.rebuildMenu()
                if trusted {
                    CGEvent.tapEnable(tap: tap, enable: true)
                    self.notifyRustFocus(bundleId: self.activeBundleId, isRemoteBrowser: self.isRemoteBrowserCached)
                }
            }
            if !CGEvent.tapIsEnabled(tap: tap), trusted {
                CGEvent.tapEnable(tap: tap, enable: true)
                // Phím gõ lúc bị ngắt không qua bộ lõi: quên từ dở để không sửa nhầm chữ.
                self.logEvent("tap-bi-tat-cho-bat-lai")
                self.notifyRustFocus(bundleId: self.activeBundleId, isRemoteBrowser: self.isRemoteBrowserCached)
            }
        }
        wd.tolerance = 1.0
        watchdogTimer = wd
        updateStatusIcon()
        rebuildMenu()
    }

    /// Chỉ coi là bấm Ctrl+Shift để chuyển Anh/Việt khi bấm nhả nhanh và giữa chừng không có phím hay
    /// chuột nào. Phím tắt toàn cục của app khác nuốt mất keyDown nên tap không thấy, phải hỏi hệ thống.
    private func isCleanModifierTap() -> Bool {
        let held = ProcessInfo.processInfo.systemUptime - ctrlShiftDownAt
        guard held < 1.0 else { return false }
        return [CGEventType.keyDown, .leftMouseDown, .scrollWheel].allSatisfy {
            CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: $0) > held
        }
    }

    /// Ghi lý do bộ gõ đổi trạng thái để lần ra lỗi chập chờn. Chỉ thời điểm, lý do, mã app:
    /// KHÔNG ghi phím hay chữ đã gõ. Nằm trên máy, tự xóa khi quá 200 KB.
    private func logEvent(_ reason: String) {
        let app = readTapState().activeBundleId
        eventLogQueue.async {
            let url = EnViMenuConfig.fileURL.deletingLastPathComponent().appendingPathComponent("events.log")
            let line = Data("\(ISO8601DateFormatter().string(from: Date())) \(reason) \(app)\n".utf8)
            defer { try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path) }
            let size = (try? FileManager.default.attributesOfItem(atPath: url.path)[.size] as? Int) ?? nil
            if let size = size, size < 200_000, let file = try? FileHandle(forWritingTo: url) {
                _ = try? file.seekToEnd()
                try? file.write(contentsOf: line)
                try? file.close()
            } else {
                try? line.write(to: url)
            }
        }
    }

    private func handleCGEvent(proxy: CGEventTapProxy, type: CGEventType, event: CGEvent) -> Unmanaged<CGEvent>? {
        let start = DispatchTime.now().uptimeNanoseconds
        callbackStart = start
        let result = autoreleasepool {
            handleCGEventInner(proxy: proxy, type: type, event: event)
        }
        // Máy thiếu RAM / quá tải thì phím gốc lọt ra màn hình (25/12). Ghi độ trễ để có số thật mà
        // tra: chỉ mili giây, không ghi phím; tối đa một dòng mỗi giây.
        let now = DispatchTime.now().uptimeNanoseconds
        let spent = (now - start) / 1_000_000
        if spent >= 100, now - lastSlowLog > 1_000_000_000 {
            lastSlowLog = now
            logEvent("xu-ly-cham-\(spent)ms")
        }
        return result
    }

    /// Xử lý một phím chỉ mất chưa tới một mili giây nhưng không được phép trễ: xếp cùng hạng với luồng
    /// âm thanh để máy tải nặng vẫn được chạy ngay. Hỏng thì vẫn giữ mức ưu tiên cũ.
    private static func makeThreadRealtime() {
        var base = mach_timebase_info_data_t()
        mach_timebase_info(&base)
        guard base.numer > 0 else { return }
        let ticksPerMs = 1_000_000 * Double(base.denom) / Double(base.numer)
        var policy = thread_time_constraint_policy_data_t(
            period: 0,
            computation: UInt32(2 * ticksPerMs),
            constraint: UInt32(10 * ticksPerMs),
            preemptible: 1
        )
        let count = MemoryLayout<thread_time_constraint_policy_data_t>.size / MemoryLayout<integer_t>.size
        withUnsafeMutablePointer(to: &policy) { pointer in
            pointer.withMemoryRebound(to: integer_t.self, capacity: count) {
                _ = thread_policy_set(
                    pthread_mach_thread_np(pthread_self()),
                    thread_policy_flavor_t(THREAD_TIME_CONSTRAINT_POLICY),
                    $0,
                    mach_msg_type_number_t(count)
                )
            }
        }
    }

    /// Nhật ký 25/12/2026: macOS ngắt bộ bắt phím mà không gửi báo, bộ canh 3 giây để lọt cả câu chữ
    /// thô. Bộ nghe này chỉ xem, không chặn phím, nên phím đầu tiên lọt qua là bật lại được ngay.
    private func startListenTap(on loop: CFRunLoop?) {
        let tap = CGEvent.tapCreate(
            tap: .cgAnnotatedSessionEventTap,
            place: .tailAppendEventTap,
            options: .listenOnly,
            eventsOfInterest: CGEventMask(1 << CGEventType.keyDown.rawValue),
            callback: { _, type, event, userInfo in
                if let userInfo = userInfo {
                    let delegate = Unmanaged<EnViMenuBarAppDelegate>.fromOpaque(userInfo).takeUnretainedValue()
                    if type != .keyDown, let own = delegate.listenTap {
                        CGEvent.tapEnable(tap: own, enable: true)
                    }
                    delegate.reviveTapIfDisabled()
                }
                return Unmanaged.passUnretained(event)
            },
            userInfo: Unmanaged.passUnretained(self).toOpaque()
        )
        guard let tap = tap else { return }
        listenTap = tap
        CFRunLoopAddSource(loop, CFMachPortCreateRunLoopSource(kCFAllocatorDefault, tap, 0), .commonModes)
        CGEvent.tapEnable(tap: tap, enable: true)
    }

    /// Chỉ gọi trên luồng bắt phím.
    private func reviveTapIfDisabled() {
        guard let tap = eventTap, !CGEvent.tapIsEnabled(tap: tap), AXIsProcessTrusted() else { return }
        CGEvent.tapEnable(tap: tap, enable: true)
        // Phím đã lọt không qua bộ lõi: quên từ dở để không sửa nhầm chữ.
        let snap = readTapState()
        notifyRustFocus(bundleId: snap.activeBundleId, isRemoteBrowser: snap.isRemoteBrowser)
        logEvent("tap-bi-tat-bat-lai-ngay")
    }

    /// Máy thiếu RAM thì macOS đẩy app ít chạy ra ổ cứng; phím kế tiếp phải chờ nạp lại. Đo 25/12/2026:
    /// 20,2 / 21,2 MB của EnVi nằm ngoài RAM lúc người dùng gõ ra chữ thô. Mỗi 2 giây gõ thử một câu
    /// cố định trên bộ lõi phụ, ngay luồng bắt phím, để đường xử lý phím không bị đẩy ra.
    private func startKeepingWarm(on loop: CFRunLoop?) {
        if warmHandle == nil { warmHandle = envi_mac_new(0, 1) }
        if let h = warmHandle { envi_mac_set_legacy_mode(h, 1) }
        let timer = CFRunLoopTimerCreateWithHandler(nil, CFAbsoluteTimeGetCurrent() + 2, 2, 0, 0) { [weak self] _ in
            guard let self = self else { return }
            self.reviveTapIfDisabled()
            guard let h = self.warmHandle else { return }
            for scalar in "nguwowfi ddawngj test ".unicodeScalars {
                let res = envi_mac_handle_key(h, scalar == " " ? 49 : 0, 0, scalar.value, 0, 0, 0)
                if res.text_utf8 != nil { envi_mac_free_string(res.text_utf8) }
            }
            // Chỉ tạo rồi bỏ, không gửi đi.
            _ = CGEvent(keyboardEventSource: self.eventSource, virtualKey: 0x33, keyDown: true)
            _ = self.readTapState()
        }
        CFRunLoopTimerSetTolerance(timer, 1)
        CFRunLoopAddTimer(loop, timer, .commonModes)
    }

    /// macOS chờ quá hạn thì tự thả phím gốc ra; lúc đó còn chèn chữ là thành "tốtoos".
    private var isCallbackTooLate: Bool {
        DispatchTime.now().uptimeNanoseconds - callbackStart > 800_000_000
    }

    private func handleCGEventInner(proxy: CGEventTapProxy, type: CGEventType, event: CGEvent) -> Unmanaged<CGEvent>? {
        let snap = readTapState()
        if snap.ctrlShiftResetGen != lastCtrlShiftResetGen {
            lastCtrlShiftResetGen = snap.ctrlShiftResetGen
            pendingCtrlShiftToggle = false
        }
        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
            // Quyền Trợ năng bị thu hồi mà vẫn bật lại tap thì bàn phím có thể kẹt.
            if let tap = eventTap, AXIsProcessTrusted() {
                CGEvent.tapEnable(tap: tap, enable: true)
            }
            // Ctrl+Shift dở dang lúc tap bị tắt không được lật chế độ về sau.
            pendingCtrlShiftToggle = false
            logEvent("tap-bi-tat")
            notifyRustFocus(bundleId: snap.activeBundleId, isRemoteBrowser: snap.isRemoteBrowser)
            return Unmanaged.passUnretained(event)
        }
        // Đang điều khiển máy khác: phím chuyển là của máy kia, đổi cả hai bên thì lệch nhau.
        let yieldsToRemote = snap.remoteMode == 0 && (snap.isRemoteBrowser || snap.isNativeRemote)
        if type == .flagsChanged {
            let flags = event.flags
            let hasCtrl = flags.contains(.maskControl)
            let hasShift = flags.contains(.maskShift)
            let hasOther = flags.contains(.maskAlternate) || flags.contains(.maskCommand)
            if snap.toggleHotkeyKind == .ctrlShift {
                if hasCtrl && hasShift && !hasOther {
                    if !pendingCtrlShiftToggle { ctrlShiftDownAt = ProcessInfo.processInfo.systemUptime }
                    pendingCtrlShiftToggle = true
                } else if pendingCtrlShiftToggle && !hasCtrl && !hasShift && !hasOther {
                    pendingCtrlShiftToggle = false
                    if isCleanModifierTap(), !yieldsToRemote {
                        DispatchQueue.main.async { [weak self] in self?.toggleVietnamese() }
                    }
                } else if hasOther {
                    pendingCtrlShiftToggle = false
                }
            }
            return Unmanaged.passUnretained(event)
        }
        guard type == .keyDown else {
            return Unmanaged.passUnretained(event)
        }
        tapStateLock.lock()
        keysDelivered &+= 1
        tapStateLock.unlock()
        pendingCtrlShiftToggle = false
        // Ignore our own synthetic injected events (zero infinite loops!)
        if event.getIntegerValueField(.eventSourceUserData) == ENVI_SYNTHETIC_TAG {
            return Unmanaged.passUnretained(event)
        }

        let flags = event.flags
        let keyCode = UInt16(event.getIntegerValueField(.keyboardEventKeycode))

        // Extract Unicode scalar on stack (zero heap allocation per keystroke).
        // Remote desktop hosts (Chrome Remote Desktop, RustDesk, AnyDesk, VNC) injecting keys from
        // Windows -> macOS often omit `unicodeString` (`actualLen == 0`), so fall back to ANSI keyCode!
        var stackBuf: (UniChar, UniChar, UniChar, UniChar) = (0, 0, 0, 0)
        var actualLen = 0
        withUnsafeMutablePointer(to: &stackBuf) { ptr in
            ptr.withMemoryRebound(to: UniChar.self, capacity: 4) { buf in
                event.keyboardGetUnicodeString(maxStringLength: 4, actualStringLength: &actualLen, unicodeString: buf)
            }
        }
        let isShiftFlag = flags.contains(.maskShift)
        let isCapsFlag = flags.contains(.maskAlphaShift)
        let rawScalar: UInt32 = actualLen > 0 ? UInt32(stackBuf.0) : 0
        let scalar: UInt32 = rawScalar != 0
            ? rawScalar
            : Self.fallbackAsciiScalar(keyCode: keyCode, upper: isShiftFlag != isCapsFlag)

        // Check customizable global toggle hotkey (Option+Z, Ctrl+Option+E, Ctrl+Shift+E, Cmd+Shift+E)
        let isCtrl = flags.contains(.maskControl)
        let isOpt = flags.contains(.maskAlternate)
        let isShift = flags.contains(.maskShift)
        let isCmd = flags.contains(.maskCommand)
        // Familiar global utility shortcuts:
        // - Ctrl+Shift+F5 (96): Open Settings
        // - Ctrl+Shift+F6 (97): Quick-convert Clipboard -> Unicode NFC
        // - Ctrl+Shift+F9 (101): Quick-strip Vietnamese diacritics in Clipboard
        if isCtrl && isShift && !isOpt && !isCmd {
            if keyCode == 96 {
                DispatchQueue.main.async { [weak self] in self?.openPreferences() }
                return nil
            }
            if keyCode == 97 {
                DispatchQueue.main.async { [weak self] in self?.convertClipboardCharset(mode: 9) }
                return nil
            }
            if keyCode == 101 {
                DispatchQueue.main.async { [weak self] in self?.convertClipboardCharset(mode: 4) }
                return nil
            }
        }

        // Check customizable global toggle hotkey (zero String compare on hot path)
        let isKeyE = (keyCode == 14) || scalar == 101 || scalar == 69 // kVK_ANSI_E or 'e'/'E' (AZERTY/Dvorak/Colemak)
        let isKeyZ = (keyCode == 6) || scalar == 122 || scalar == 90  // kVK_ANSI_Z or 'z'/'Z' (AZERTY/Dvorak/Colemak)
        let matchedHotkey: Bool = switch snap.toggleHotkeyKind {
        case .optZ: isOpt && !isCtrl && !isShift && !isCmd && isKeyZ
        case .ctrlShiftE: isCtrl && isShift && !isOpt && !isCmd && isKeyE
        case .cmdShiftE: isCmd && isShift && !isCtrl && !isOpt && isKeyE
        case .ctrlOptE: isCtrl && isOpt && !isShift && !isCmd && isKeyE
        case .ctrlShift: false
        }
        if matchedHotkey, !yieldsToRemote {
            // Giữ phím tắt: hệ thống lặp phím, chuyển qua lại liên tục rồi dừng ở chế độ ngẫu nhiên.
            guard event.getIntegerValueField(.keyboardEventAutorepeat) == 0 else { return nil }
            DispatchQueue.main.async { [weak self] in self?.toggleVietnamese() }
            return nil
        }

        // Ctrl+Option+L ("lỗi"): lưu đoạn vừa gõ để tra lỗi bộ gõ.
        if isCtrl && isOpt && !isCmd && !isShift && keyCode == 37 {
            DispatchQueue.main.async { [weak self] in self?.saveTypingReport() }
            return nil
        }

        // Instant Panic Reset (Ctrl+Option+Esc): reset Rust engine cleanly
        if isCtrl && isOpt && !isCmd && keyCode == 53 {
            DispatchQueue.main.async { [weak self] in self?.panicResetAll() }
            return nil
        }

        if (!snap.vietnameseEnabled && !snap.macrosOnly) || snap.isBypassApp || snap.isMacBuiltinVnActive {
            return Unmanaged.passUnretained(event)
        }
        // Refresh cached remote-tab state ONLY on actual browser tab-switch shortcuts
        // (Ctrl+Tab, Cmd+1..9, Cmd+T/W/L, Cmd+Opt+Left/Right) — never on Cmd+C/V/A/Z.
        if snap.isBrowser && (isCmd || isCtrl) {
            let isTabNav = (isCtrl && keyCode == 48)
                || (isCmd && (keyCode == 17 || keyCode == 13 || keyCode == 37 || (keyCode >= 18 && keyCode <= 29)))
                || (isCmd && isOpt && (keyCode == 123 || keyCode == 124))
            if isTabNav {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) { [weak self] in
                    self?.refreshRemoteBrowserAsync()
                }
            }
        }
        // Trang có thể thành phiên từ xa mà không đổi tên tab: đang gõ thì thỉnh thoảng xem lại.
        if snap.isBrowser, Date().timeIntervalSince(lastRemoteCheck) > 2 {
            lastRemoteCheck = Date()
            DispatchQueue.main.async { [weak self] in self?.refreshRemoteBrowserAsync() }
        }
        // Remote Desktop handling:
        // - mode 0 (default): yield cleanly so remote Vietnamese IME handles typing without conflict.
        // - mode 1: compose locally via SafeCommit so users can type Vietnamese into remote PCs without a VN IME.
        if yieldsToRemote {
            return Unmanaged.passUnretained(event)
        }

        var nsMods: UInt64 = 0
        if isShift { nsMods |= (1 << 17) }
        if isCtrl { nsMods |= (1 << 18) }
        if isOpt { nsMods |= (1 << 19) }
        if isCmd { nsMods |= (1 << 20) }

        let isRepeat = event.getIntegerValueField(.keyboardEventAutorepeat) != 0
        if snap.vietnameseEnabled, !isCmd, !isCtrl, !isOpt,
           UnicodeScalar(scalar).map({ CharacterSet.alphanumerics.contains($0) }) ?? false {
            // Đọc con trỏ `handle` hoàn toàn bên trong `engineLock` để chống Use-After-Free khi app đang thoát.
            engineLock.lock()
            let isSlip: Bool
            if let h = self.handle {
                isSlip = envi_mac_is_key_slip(h, keyCode, UInt64(event.timestamp / 1_000_000), isRepeat ? 1 : 0) == 1
            } else {
                isSlip = false
            }
            engineLock.unlock()
            if isSlip { return nil }
        }

        // Smooth 60fps auto-repeat bypass: holding ANY key (Backspace, WASD in games, or macOS Press-and-Hold)
        // resets the composing word cleanly and passes straight through.
        // Công cụ khác bơm cả chuỗi trong một phím: bộ lõi chỉ thấy ký tự đầu, giữ bộ đệm là lệch màn hình.
        // Giữ Delete để xóa thì mỗi nhịp vẫn đúng một ký tự: đưa cho bộ lõi để còn nhớ từ phía trước.
        let heldDelete = keyCode == 51 && !isCmd && !isOpt && !isCtrl
        if (isRepeat && !heldDelete) || actualLen > 1 {
            if actualLen > 1 { logEvent("phim-nhieu-ky-tu") }
            notifyRustFocus(bundleId: snap.activeBundleId, isRemoteBrowser: snap.isRemoteBrowser)
            return Unmanaged.passUnretained(event)
        }

        let letter = !isCmd && !isCtrl && !isOpt
            && (UnicodeScalar(scalar).map { CharacterSet.letters.contains($0) } ?? false)
        // Bấm chuột sang ô khác giữa từ: ô mới có thể có gợi ý nên phải dò lại.
        if letter, !typingWord || probedGen != snap.ctrlShiftResetGen {
            probedGen = snap.ctrlShiftResetGen
            probeSuggestionField(inBrowser: snap.isBrowser)
        }
        typingWord = letter
        if keyCode == 51, !isCmd, !isOpt, !isCtrl,
           event.getIntegerValueField(.keyboardEventAutorepeat) == 0,
           deleteOnlyRemovesSuggestion(snap) {
            return Unmanaged.passUnretained(event)
        }

        let tsMs = UInt64(event.timestamp / 1_000_000)
        engineLock.lock()
        guard let h = self.handle else {
            engineLock.unlock()
            return Unmanaged.passUnretained(event)
        }
        keysSeen &+= 1
        let res = envi_mac_handle_key(h, keyCode, nsMods, scalar, tsMs, 0, 0)
        engineLock.unlock()
        if isCmd || isCtrl || isOpt || Self.caretKeys.contains(keyCode) { recallTextSoon() }
        defer {
            if res.text_utf8 != nil {
                envi_mac_free_string(res.text_utf8)
            }
        }

        switch res.kind {
        case ENVI_MAC_PASS_THROUGH, ENVI_MAC_YIELD_TO_APP, ENVI_MAC_UNMARK_TEXT:
            return Unmanaged.passUnretained(event)
        case ENVI_MAC_HANDLED_NO_OP:
            return nil
        case ENVI_MAC_INSERT_TEXT:
            // Cross-window focus-epoch guard: ONLY drop if `res.focus_epoch` is strictly OLDER
            // than `latestEpoch` (focus moved forward while keystroke was in flight). Never drop
            // when `res.focus_epoch >= latestEpoch`.
            let latestEpoch = readTapState().focusEpoch
            if res.focus_epoch != 0 && latestEpoch != 0 && res.focus_epoch < latestEpoch {
                logEvent("bo-chen-vi-doi-cua-so")
                return Unmanaged.passUnretained(event)
            }
            if isCallbackTooLate {
                logEvent("bo-chen-vi-tre")
                notifyRustFocus(bundleId: snap.activeBundleId, isRemoteBrowser: snap.isRemoteBrowser)
                return Unmanaged.passUnretained(event)
            }
            let text = res.text_utf8.map { String(cString: $0) } ?? ""
            let clearing = currentSuggestionField().0 != .none
            injectBackspacesAndText(proxy: proxy, backspaces: res.backspaces, text: text, isLowPower: snap.isLowPower, clearingSuggestion: clearing)
            // Enter / Tab không nằm trong chữ chèn lại: nuốt đi thì tin nhắn không gửi (24/12).
            // Chữ đã vào hàng bằng tapPostEvent nên phím thật đến sau, đúng thứ tự.
            let code = event.getIntegerValueField(.keyboardEventKeycode)
            if code == 36 || code == 48 || code == 76 {
                return Unmanaged.passUnretained(event)
            }
            return nil
        default:
            return Unmanaged.passUnretained(event)
        }
    }

    private func currentSuggestionField() -> (SuggestionField, AXUIElement?) {
        tapStateLock.lock()
        defer { tapStateLock.unlock() }
        return (suggestionField, suggestionElement)
    }

    /// Chạy ở phím đầu của từ: tới lúc cần sửa chữ (phím thứ hai trở đi) thường đã có kết quả.
    private func probeSuggestionField(inBrowser: Bool) {
        suggestionQueue.async { [weak self] in
            let (field, element) = SuggestionProbe.current(inBrowser: inBrowser)
            guard let self = self else { return }
            self.tapStateLock.lock()
            let changed = self.suggestionField != field
            self.suggestionField = field
            self.suggestionElement = element
            self.tapStateLock.unlock()
            if changed, field != .none { self.logEvent("o-co-goi-y-\(field)") }
        }
    }

    /// Người dùng bấm Delete khi gợi ý đang bôi đen: màn hình chỉ mất gợi ý, từ đang gõ còn nguyên nên
    /// bộ lõi không được bớt chữ. Không hỏi được ô nhập thì quên từ, thà không đặt dấu còn hơn xóa nhầm.
    private func deleteOnlyRemovesSuggestion(_ snap: TapStateSnapshot) -> Bool {
        let (field, element) = currentSuggestionField()
        guard field != .none else { return false }
        guard let length = element.flatMap(SuggestionProbe.selectedLength) else {
            notifyRustFocus(bundleId: snap.activeBundleId, isRemoteBrowser: snap.isRemoteBrowser)
            return true
        }
        return length > 0
    }

    /// Ánh xạ mã phím ảo `kVK_ANSI_*` của macOS sang ký tự ASCII khi ứng dụng điều khiển từ xa
    /// (Chrome Remote Desktop / RustDesk / AnyDesk / VNC) phát sự kiện `CGEvent` không kèm `unicodeString`.
    private static func fallbackAsciiScalar(keyCode: UInt16, upper: Bool) -> UInt32 {
        let lower: UInt32? = switch keyCode {
        case 0x00: 97  // a
        case 0x0B: 98  // b
        case 0x08: 99  // c
        case 0x02: 100 // d
        case 0x0E: 101 // e
        case 0x03: 102 // f
        case 0x05: 103 // g
        case 0x04: 104 // h
        case 0x22: 105 // i
        case 0x26: 106 // j
        case 0x28: 107 // k
        case 0x25: 108 // l
        case 0x2E: 109 // m
        case 0x2D: 110 // n
        case 0x1F: 111 // o
        case 0x23: 112 // p
        case 0x0C: 113 // q
        case 0x0F: 114 // r
        case 0x01: 115 // s
        case 0x11: 116 // t
        case 0x20: 117 // u
        case 0x09: 118 // v
        case 0x0D: 119 // w
        case 0x07: 120 // x
        case 0x10: 121 // y
        case 0x06: 122 // z
        case 0x12: 49  // 1
        case 0x13: 50  // 2
        case 0x14: 51  // 3
        case 0x15: 52  // 4
        case 0x17: 53  // 5
        case 0x16: 54  // 6
        case 0x1A: 55  // 7
        case 0x1C: 56  // 8
        case 0x19: 57  // 9
        case 0x1D: 48  // 0
        case 0x21: 91  // [
        case 0x1E: 93  // ]
        default: nil
        }
        guard let ch = lower else { return 0 }
        return (upper && ch >= 97 && ch <= 122) ? (ch - 32) : ch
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

    private static func stripBrowserSuffix(_ title: String) -> String {
        let suffixes = [
            "google chrome", "microsoft edge", "brave", "mozilla firefox",
            "firefox", "opera", "vivaldi", "cốc cốc", "arc", "safari", "chromium",
        ]
        var t = title.trimmingCharacters(in: .whitespacesAndNewlines)
        for sep in [" - ", " — ", " – "] {
            if let range = t.range(of: sep, options: .backwards) {
                let tail = String(t[range.upperBound...]).trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
                if suffixes.contains(tail) {
                    t = String(t[..<range.lowerBound]).trimmingCharacters(in: .whitespacesAndNewlines)
                    break
                }
            }
        }
        return t
    }

    private func rememberRemoteTitle(_ title: String) {
        let trimmed = Self.stripBrowserSuffix(title)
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
            }
        }
    }

    /// Chạy trên `remoteCheckQueue`.
    private func queryBrowserRemoteTab(pid: pid_t) -> (RemoteTab.Kind, String) {
        let app = AXUIElementCreateApplication(pid)
        // Không chặn luồng chính nên chờ được lâu hơn: trang đang chiếu màn hình trả lời chậm.
        AXUIElementSetMessagingTimeout(app, 0.25)
        let root = AccessibilityNode(element: app)
        guard let window = root.element(kAXFocusedWindowAttribute) else { return (.unknown, "") }
        let title = ((window.text(kAXTitleAttribute) ?? nil) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        let key = "\(pid):\(title)"
        // Chỉ nhớ ngắn hạn: tên tab giữ nguyên mà trang bên trong vẫn đổi được.
        if key == lastLocalTab.key, Date().timeIntervalSince(lastLocalTab.at) < 2 { return (.local, "") }
        let kind = RemoteTab.isRemote(title: title)
            ? .remote : RemoteTab.kind(window: window, focused: root.element(kAXFocusedUIElementAttribute))
        if kind == .remote { rememberRemoteTitle(title) }
        if kind == .local {
            lastLocalTab = (key, Date())
            let base = Self.stripBrowserSuffix(title)
            DispatchQueue.main.async { [weak self] in self?.knownRemoteTitles.remove(base) }
        }
        return (kind, kind == .remote ? title : "")
    }

    private func injectBackspacesAndText(proxy: CGEventTapProxy, backspaces: Int, text: String, isLowPower: Bool, clearingSuggestion: Bool = false) {
        // Use persistent `.privateState` source and printable non-letter keyCode `0x2A` (`kVK_ANSI_Backslash`):
        // - `0xFE` is out-of-range and dropped by WindowServer/Chromium.
        // - `0x00` (`kVK_ANSI_A`) collides during fast `a`->`f`/`r`/`s` rollover (`chào`, `vào`, `cả`, `các`).
        // - `0x2A` is a valid printable ANSI keycode that never collides with any `a-z` key.
        // Không chèn độ trễ: đo 25/12/2026, Claude Code 2.1.358 nhận đúng khi xóa và chữ đến cùng một lượt.
        let src = self.eventSource ?? CGEventSource(stateID: .privateState)
        for step in SuggestionPolicy.erase(Int(backspaces), clearingSuggestion: clearingSuggestion) {
            var vk: CGKeyCode = 0x33
            var units: [UniChar] = []
            if case .text(let text) = step {
                vk = 0x2A
                units = Array(text.utf16)
            }
            if let down = CGEvent(keyboardEventSource: src, virtualKey: vk, keyDown: true),
               let up = CGEvent(keyboardEventSource: src, virtualKey: vk, keyDown: false) {
                for item in [down, up] {
                    item.flags = []
                    item.setIntegerValueField(.eventSourceUserData, value: ENVI_SYNTHETIC_TAG)
                    if !units.isEmpty {
                        item.keyboardSetUnicodeString(stringLength: units.count, unicodeString: &units)
                    }
                    item.tapPostEvent(proxy)
                }
            }
        }
        // Mỗi sự kiện chỉ mang một chữ. Gói nhiều chữ thì Chromium báo phím 229 và khung dòng lệnh trong
        // các IDE đọc lại ô nhập bằng hẹn giờ: máy bận là gửi trùng ("winấnanxasuanxasu", 25/12).
        _ = isLowPower
        for units in InjectedText.events(text) {
            let isNewline = units == [0x0A]
            var units = units
            for isDown in [true, false] {
                guard let item = CGEvent(keyboardEventSource: src, virtualKey: isNewline ? 0x24 : 0x2A, keyDown: isDown)
                else { continue }
                // Shift+Return: trong khung chat, Return trần sẽ gửi đi tin nhắn đang soạn dở.
                item.flags = isNewline ? .maskShift : []
                item.setIntegerValueField(.eventSourceUserData, value: ENVI_SYNTHETIC_TAG)
                if !isNewline {
                    item.keyboardSetUnicodeString(stringLength: units.count, unicodeString: &units)
                }
                item.tapPostEvent(proxy)
            }
        }
    }

    private static let nativeRemoteKeywords: [String] = [
        "rustdesk", "anydesk", "teamviewer", "com.microsoft.rdc", "vnc", "parsec", "splashtop",
        "nomachine", "moonlight", "screensharing", "todesk", "sunlogin", "utm",
        "vmware", "parallels", "virtualbox", "ultraviewer", "deskin", "citrix",
        "jumpdesktop", "royaltsx",
    ]

    private func isNativeRemoteBundle(_ bundleId: String) -> Bool {
        let lower = bundleId.lowercased()
        return Self.nativeRemoteKeywords.contains { lower.contains($0) }
    }

    @objc private func toggleVietnamese() {
        config.vietnameseEnabled.toggle()
        logEvent(config.vietnameseEnabled ? "chuyen-sang-Viet" : "chuyen-sang-Anh")
        // Hai âm khác nhau: lỡ chạm phím chuyển thì nghe là biết ngay đang ở chế độ nào.
        if config.toggleSound { NSSound(named: config.vietnameseEnabled ? "Pop" : "Tink")?.play() }
        // Đang mở Cài đặt thì nhớ cho app đứng trước, không thì quay lại app là bị lật ngược.
        if !typingBundleId.isEmpty {
            config.appInputStates[typingBundleId] = config.vietnameseEnabled
        }
        publishTapState()
        // Bỏ từ đang gõ dở: nếu giữ, lần bật lại sẽ xóa lấn vào chữ gõ trong lúc tắt (24/12).
        notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemoteBrowserCached)
        prefsWindow?.syncLiveState(enabled: config.vietnameseEnabled, method: config.method)
        config.save()
        updateStatusIcon()
        rebuildMenu()
    }

    @objc private func selectTelex() { config.method = 0; applyAndSave() }
    @objc private func selectVni() { config.method = 1; applyAndSave() }
    @objc private func selectViqr() { config.method = 2; applyAndSave() }

    @objc private func transformClipboard(_ sender: NSMenuItem) {
        let pb = NSPasteboard.general
        guard let input = pb.string(forType: .string), !input.isEmpty else { return }
        let mode = UInt8(clamping: sender.tag)
        guard let cPtr = input.withCString({ envi_mac_convert_charset($0, mode) }) else { return }
        defer { envi_mac_free_string(cPtr) }
        let out = String(cString: cPtr)
        pb.clearContents()
        // Đánh dấu tạm thời để trình quản lý lịch sử clipboard / Universal Clipboard không lưu lại.
        pb.setData(Data(), forType: NSPasteboard.PasteboardType("org.nspasteboard.TransientType"))
        pb.setString(out, forType: .string)
        NSSound.beep()
    }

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

    private func reportUpdate(_ text: String, isBusy: Bool, color: NSColor) {
        if let window = prefsWindow {
            window.setUpdateStatus(text, isBusy: isBusy, color: color)
        } else if updateNeedsAnswer, !isBusy {
            let alert = NSAlert()
            alert.messageText = text
            NSApp.activate(ignoringOtherApps: true)
            alert.runModal()
        }
        if !isBusy { updateNeedsAnswer = false }
    }

    private func checkForUpdates(silent: Bool) {
        guard !isCheckingUpdates && !isUpdating else { return }
        isCheckingUpdates = true
        updateNeedsAnswer = !silent
        let lang = config.uiLanguage
        if !silent {
            reportUpdate(
                EnViL10n.t(lang, vi: "Đang kiểm tra cập nhật…", en: "Checking for updates…"),
                isBusy: true,
                color: .secondaryLabelColor
            )
        }
        guard let url = URL(string: "https://api.github.com/repos/npst6/EnVi/releases/latest") else { return }
        var req = URLRequest(url: url)
        req.timeoutInterval = 8
        req.setValue("EnVi-AutoUpdater", forHTTPHeaderField: "User-Agent")

        // Use an ephemeral URLSession (zero disk/SQLite cache) with strict TLS 1.2+
        let cfg = URLSessionConfiguration.ephemeral
        cfg.urlCache = nil
        cfg.requestCachePolicy = .reloadIgnoringLocalCacheData
        cfg.tlsMinimumSupportedProtocolVersion = .TLSv12
        let session = URLSession(configuration: cfg)
        session.dataTask(with: req) { [weak self] data, _, err in
            defer { session.finishTasksAndInvalidate() }
            guard let self = self else { return }
            let currentVer = (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String) ?? "1.0.8"
            let curLang = self.config.uiLanguage
            guard err == nil,
                  let data = data,
                  let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let tagName = json["tag_name"] as? String else {
                DispatchQueue.main.async {
                    self.isCheckingUpdates = false
                    if !silent {
                        self.reportUpdate(
                            EnViL10n.t(curLang, vi: "Không kết nối được GitHub Releases", en: "Could not reach GitHub Releases"),
                            isBusy: false,
                            color: .systemOrange
                        )
                    }
                }
                return
            }

            // Only offer releases that actually ship the macOS DMG (a congested macOS CI runner can
            // publish Windows/Linux first) so clicking "Update" never hits a 404.
            let assets = (json["assets"] as? [[String: Any]]) ?? []
            // Chưa có chữ ký thì chưa mời cập nhật (máy phát hành ký sau khi CI dựng xong).
            let names = Set(assets.compactMap { $0["name"] as? String })
            let hasDmg = names.contains(Self.macDmgName) && names.contains("SHA256SUMS.sig")

            DispatchQueue.main.async {
                self.isCheckingUpdates = false
                if hasDmg && self.isNewerVersion(tagName, than: currentVer) {
                    if self.pendingUpdateTag != tagName {
                        self.autoRetryAfter = .distantPast
                    }
                    self.pendingUpdateTag = tagName
                    self.rebuildMenu()
                    if silent {
                        self.reportUpdate(
                            EnViL10n.t(curLang, vi: "Có bản mới \(tagName), sẽ tự cài khi máy rảnh", en: "\(tagName) will install when the Mac is idle"),
                            isBusy: false,
                            color: .systemBlue
                        )
                    } else {
                        // User explicitly asked: install immediately (one click).
                        self.runAutoUpdateInstaller(tagName: tagName)
                    }
                } else if !silent {
                    self.reportUpdate(
                        EnViL10n.t(curLang, vi: "✓ Đang ở bản mới nhất (v\(currentVer))", en: "✓ Up to date (v\(currentVer))"),
                        isBusy: false,
                        color: .systemGreen
                    )
                }
            }
        }.resume()
    }

    private func panicResetAll() {
        ctrlShiftResetGen &+= 1
        publishTapState()
        notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemoteBrowserCached)
    }

    @objc private func checkForUpdatesManually() {
        checkForUpdates(silent: false)
    }

    @objc private func installPendingUpdate() {
        guard !pendingUpdateTag.isEmpty else {
            checkForUpdates(silent: false)
            return
        }
        updateNeedsAnswer = true
        runAutoUpdateInstaller(tagName: pendingUpdateTag)
    }

    /// Tự cài rồi mở lại, không hỏi (anh Tùng chốt 25/12/2026). Chỉ làm khi đã ngơi tay 30 giây để không cắt
    /// ngang chữ đang gõ, và khi không phải hỏi mật khẩu quản trị. Hỏng tạm thời thì 10 phút sau thử lại.
    private func installUpdateWhenIdle() {
        guard !pendingUpdateTag.isEmpty, Date() >= autoRetryAfter, !isUpdating, prefsWindow == nil,
              CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: .keyDown) > 30,
              CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: .leftMouseDown) > 30,
              isAppWritable else { return }
        autoRetryAfter = Date().addingTimeInterval(600)
        updateNeedsAnswer = false
        runAutoUpdateInstaller(tagName: pendingUpdateTag)
    }

    private var isAppWritable: Bool {
        let fm = FileManager.default
        let appPath = "/Applications/EnVi.app"
        return fm.isWritableFile(atPath: "/Applications")
            && (!fm.fileExists(atPath: appPath) || fm.isWritableFile(atPath: appPath))
    }

    /// Nếu `/Applications/EnVi.app` (hoặc `/Applications`) không ghi được bằng quyền hiện tại (vd từng cài bằng root),
    /// xin quyền quản trị đúng một lần để lần này và mọi lần tự cập nhật sau thay app không cần hỏi lại.
    private func ensureAppIsUpdatable() -> Bool {
        let fm = FileManager.default
        let appPath = "/Applications/EnVi.app"
        if isAppWritable { return true }
        let user = NSUserName()
        guard user.range(of: #"^[A-Za-z0-9._-]+$"#, options: .regularExpression) != nil else { return false }
        let src = "do shell script \"chown -R \(user) \(appPath) 2>/dev/null; chmod u+w /Applications \(appPath) 2>/dev/null; true\" with administrator privileges"
        var errInfo: NSDictionary?
        _ = NSAppleScript(source: src)?.executeAndReturnError(&errInfo)
        return errInfo == nil && (!fm.fileExists(atPath: appPath) || fm.isWritableFile(atPath: appPath))
    }

    private func setUpdateFailed(_ vi: String, _ en: String) {
        DispatchQueue.main.async {
            self.isUpdating = false
            self.rebuildMenu()
            self.reportUpdate(EnViL10n.t(self.config.uiLanguage, vi: vi, en: en), isBusy: false, color: .systemOrange)
        }
    }

    private func runAutoUpdateInstaller(tagName: String) {
        guard !isUpdating else { return }
        // Strict semver tag validation (`vX.Y.Z`) prevents URL injection.
        guard tagName.range(of: #"^v[0-9]+\.[0-9]+\.[0-9]+$"#, options: .regularExpression) != nil else { return }
        // Đặt cờ trước: hộp thoại xin quyền chạy vòng lặp riêng, bộ hẹn giờ vẫn có thể gọi lại hàm này.
        isUpdating = true
        guard ensureAppIsUpdatable() else {
            setUpdateFailed("⚠ Cần quyền quản trị để cập nhật /Applications/EnVi.app", "⚠ Admin rights needed to update /Applications/EnVi.app")
            return
        }
        rebuildMenu()
        reportUpdate(
            EnViL10n.t(config.uiLanguage, vi: "Đang tải & kiểm chữ ký…", en: "Downloading & verifying signature…"),
            isBusy: true,
            color: .systemBlue
        )
        DispatchQueue.global(qos: .utility).async { [weak self] in
            self?.downloadVerifyInstall(tagName: tagName)
        }
    }

    private func download(_ address: String) -> Data? {
        guard let url = URL(string: address) else { return nil }
        let cfg = URLSessionConfiguration.ephemeral
        cfg.tlsMinimumSupportedProtocolVersion = .TLSv12
        cfg.timeoutIntervalForResource = 120
        let session = URLSession(configuration: cfg)
        defer { session.finishTasksAndInvalidate() }
        let done = DispatchSemaphore(value: 0)
        var result: Data?
        session.dataTask(with: url) { data, response, _ in
            if (response as? HTTPURLResponse)?.statusCode == 200 { result = data }
            done.signal()
        }.resume()
        done.wait()
        return result
    }

    private func signatureOK(tag: String, sums: Data, sig: Data, sha: String) -> Bool {
        sums.withUnsafeBytes { (sumsRaw: UnsafeRawBufferPointer) -> Bool in
            sig.withUnsafeBytes { (sigRaw: UnsafeRawBufferPointer) -> Bool in
                envi_mac_verify_update(
                    tag,
                    sumsRaw.bindMemory(to: UInt8.self).baseAddress,
                    sumsRaw.count,
                    sigRaw.bindMemory(to: UInt8.self).baseAddress,
                    sigRaw.count,
                    Self.macDmgName,
                    sha
                ) == 1
            }
        }
    }

    /// Không tải script từ GitHub về chạy nữa: chỉ cài DMG đã kiểm chữ ký bằng script đóng sẵn trong app.
    private func downloadVerifyInstall(tagName: String) {
        let base = "https://github.com/npst6/EnVi/releases/download/\(tagName)"
        guard let sums = download("\(base)/SHA256SUMS.txt"),
              let sig = download("\(base)/SHA256SUMS.sig"),
              let dmg = download("\(base)/\(Self.macDmgName)") else {
            setUpdateFailed("⚠ Lỗi tải bản mới (bản cũ vẫn an toàn)", "⚠ Download failed (current version safe)")
            return
        }
        let sha = SHA256.hash(data: dmg).map { String(format: "%02x", $0) }.joined()
        guard signatureOK(tag: tagName, sums: sums, sig: sig, sha: sha) else {
            setUpdateFailed("⚠ Chữ ký không hợp lệ, không cài", "⚠ Invalid signature, not installed")
            return
        }
        let fm = FileManager.default
        let dir = fm.temporaryDirectory.appendingPathComponent("envi-update-\(UUID().uuidString)")
        let dmgURL = dir.appendingPathComponent(Self.macDmgName)
        let scriptURL = dir.appendingPathComponent("install-macos.sh")
        do {
            guard let bundled = Bundle.main.url(forResource: "install-macos", withExtension: "sh") else {
                throw CocoaError(.fileNoSuchFile)
            }
            try fm.createDirectory(at: dir, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
            try dmg.write(to: dmgURL)
            // Chép ra ngoài vì script sẽ thay chính EnVi.app đang chứa nó.
            try fm.copyItem(at: bundled, to: scriptURL)
            // Detach via `nohup` so `pkill EnVi` inside the installer cannot terminate it mid-copy.
            let proc = Process()
            proc.executableURL = URL(fileURLWithPath: "/bin/bash")
            proc.arguments = ["-c", #"nohup /bin/bash "$1" "$2" >/dev/null 2>&1 &"#, "_", scriptURL.path, dmgURL.path]
            try proc.run()
        } catch {
            setUpdateFailed("⚠ Không khởi chạy được trình cập nhật", "⚠ Failed to launch updater")
            return
        }
        DispatchQueue.main.async {
            self.reportUpdate(
                EnViL10n.t(self.config.uiLanguage, vi: "Đang cài đặt bản mới, EnVi sẽ tự khởi động lại…", en: "Installing update, EnVi will relaunch…"),
                isBusy: true,
                color: .systemBlue
            )
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 45.0) { [weak self] in
            self?.setUpdateFailed("⚠ Chưa cài được bản mới, thử lại sau", "⚠ Update did not finish, try again later")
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
        let initial = EnViPrefsState(
            enabled: config.vietnameseEnabled,
            launchAtLogin: isLaunchAtLoginEnabled(),
            method: config.method,
            modernTone: config.modernTone != 0,
            smartRestore: config.smartRestore,
            autoCorrect: config.autoCorrect,
            autoCapitalize: config.autoCapitalize,
            quickTyping: config.quickTyping,
            macroInEnglish: config.macroInEnglish,
            toggleSound: config.toggleSound,
            wStandaloneUHorn: config.wStandaloneUHorn,
            quitRivals: config.quitRivals,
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
        let controller = EnViPreferencesWindowController(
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
                let oldMacroEnabled = self.config.macroEnabled

                self.config.vietnameseEnabled = st.enabled
                if oldEnabled != st.enabled, !self.typingBundleId.isEmpty {
                    // Không nhớ theo app thì vừa quay lại app là công tắc bị lật ngược.
                    self.config.appInputStates[self.typingBundleId] = st.enabled
                }
                self.config.method = st.method
                self.config.modernTone = st.modernTone ? 1 : 0
                self.config.smartRestore = st.smartRestore
                self.config.autoCorrect = st.autoCorrect
                self.config.autoCapitalize = st.autoCapitalize
                self.config.quickTyping = st.quickTyping
                self.config.macroInEnglish = st.macroInEnglish
                self.config.toggleSound = st.toggleSound
                self.config.wStandaloneUHorn = st.wStandaloneUHorn
                self.config.quitRivals = st.quitRivals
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
                self.publishTapState()
                self.checkRivals()

                if oldAppearance != st.appearanceMode {
                    EnViL10n.applyAppearance(st.appearanceMode)
                }
                if oldLaunch != st.launchAtLogin {
                    self.setLaunchAtLogin(st.launchAtLogin)
                }
                self.engineLock.lock()
                if let h = self.handle {
                    envi_mac_set_config(h, self.config.method, self.config.modernTone)
                    envi_mac_set_smart_restore(h, st.smartRestore ? 1 : 0)
                    envi_mac_set_auto_correct(h, st.autoCorrect ? 1 : 0)
                    envi_mac_set_auto_capitalize(h, st.autoCapitalize ? 1 : 0)
                    envi_mac_set_quick_typing(h, st.quickTyping ? 1 : 0)
                    envi_mac_set_w_standalone_u_horn(h, st.wStandaloneUHorn ? 1 : 0)
                    envi_mac_set_remote_policy(h, st.remoteMode)
                }
                self.engineLock.unlock()
                self.config.save()
                if oldEnabled != st.enabled || oldBadge != st.badgeStyle || oldLang != st.uiLanguage || oldHotkey != st.toggleHotkey {
                    self.updateStatusIcon()
                }
                if oldEnabled != st.enabled || oldMethod != st.method || oldLang != st.uiLanguage {
                    self.rebuildMenu()
                }
                if oldMacros != st.macros || oldMacroEnabled != st.macroEnabled {
                    self.loadMacrosIntoEngine()
                }
            },
            onSaveTypingReport: { [weak self] in self?.saveTypingReport() },
            onConvertClipboard: { [weak self] mode in self?.convertClipboardCharset(mode: mode) ?? false },
            onCheckUpdates: { [weak self] in self?.checkForUpdates(silent: false) },
            onWindowClose: { [weak self] in
                self?.prefsWindow = nil
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                    malloc_zone_pressure_relief(nil, 0)
                }
            }
        )
        self.prefsWindow = controller
        controller.showWindow(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    @discardableResult
    private func convertClipboardCharset(mode: UInt8) -> Bool {
        let pb = NSPasteboard.general
        guard let str = pb.string(forType: .string), !str.isEmpty else { return false }
        return str.withCString { ptr in
            if let outPtr = envi_mac_convert_charset(ptr, mode) {
                defer { envi_mac_free_string(outPtr) }
                let converted = String(cString: outPtr)
                let item = NSPasteboardItem()
                item.setString(converted, forType: .string)
                item.setData(Data(), forType: NSPasteboard.PasteboardType("org.nspasteboard.TransientType"))
                pb.clearContents()
                return pb.writeObjects([item])
            }
            return false
        }
    }

    /// Đoạn gõ chỉ nằm trong RAM; đây là chỗ DUY NHẤT ghi nó ra đĩa, khi người dùng chủ động bấm.
    /// Tệp chỉ chủ máy đọc được, không gửi đi đâu.
    @objc private func saveTypingReport() {
        var report = ""
        engineLock.lock()
        if let h = handle, let ptr = envi_mac_take_typing_report(h) {
            report = String(cString: ptr)
            envi_mac_free_string(ptr)
        }
        engineLock.unlock()
        var saved = false
        if !report.isEmpty {
            let dir = EnViMenuConfig.fileURL.deletingLastPathComponent().appendingPathComponent("loi-go")
            let version = (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String) ?? "?"
            let body = "EnVi \(version) | \(activeBundleId) | telex=\(config.method == 0) smartRestore=\(config.smartRestore) autoCorrect=\(config.autoCorrect)\n\(report)"
            let url = dir.appendingPathComponent("loi-\(Int(Date().timeIntervalSince1970)).txt")
            try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
            saved = FileManager.default.createFile(atPath: url.path, contents: Data(body.utf8), attributes: [.posixPermissions: 0o600])
        }
        // Báo ngay trên thanh menu, không cướp con trỏ.
        statusItem?.button?.title = saved ? " ✓ đã lưu" : " ✗ chưa có gì"
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.0) { [weak self] in
            self?.statusItem?.button?.title = ""
            self?.updateStatusIcon()
        }
    }

    @objc private func exportDiagnostics() {
        engineLock.lock()
        let ptr = handle.flatMap { envi_mac_export_diagnostics_json($0) }
        engineLock.unlock()
        guard let ptr = ptr else { return }
        defer { envi_mac_free_string(ptr) }
        let json = String(cString: ptr)
        let outURL = URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Desktop/envi-diagnostics.json")
        try? json.write(to: outURL, atomically: true, encoding: .utf8)
        try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: outURL.path)
    }

    private var launchAgentURL: URL {
        URL(fileURLWithPath: NSHomeDirectory())
            .appendingPathComponent("Library/LaunchAgents/io.github.npst6.EnVi.plist")
    }

    private func isLaunchAtLoginEnabled() -> Bool {
        FileManager.default.fileExists(atPath: launchAgentURL.path)
    }

    private func setLaunchAtLogin(_ enabled: Bool) {
        if config.launchAtLogin != enabled {
            config.launchAtLogin = enabled
            config.save()
        }
        let url = launchAgentURL
        DispatchQueue.global(qos: .utility).async {
            let fm = FileManager.default
            let legacyUrl = url.deletingLastPathComponent().appendingPathComponent("io.github.npst6.EV.plist")
            try? fm.removeItem(at: legacyUrl)
            if !enabled {
                try? fm.removeItem(at: url)
            } else {
                let dir = url.deletingLastPathComponent()
                try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
                let plist: [String: Any] = [
                    "Label": "io.github.npst6.EnVi",
                    "ProgramArguments": ["/Applications/EnVi.app/Contents/MacOS/EnVi"],
                    "RunAtLoad": true,
                    "KeepAlive": ["SuccessfulExit": false],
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
        engineLock.lock()
        if let h = handle {
            envi_mac_set_config(h, config.method, config.modernTone)
        }
        engineLock.unlock()
        prefsWindow?.syncLiveState(enabled: config.vietnameseEnabled, method: config.method)
        config.save()
        updateStatusIcon()
        rebuildMenu()
    }

    private func loadMacrosIntoEngine() {
        engineLock.lock()
        defer { engineLock.unlock() }
        guard let h = handle else { return }
        envi_mac_clear_macros(h)
        guard config.macroEnabled else { return }
        for (k, v) in config.macros {
            k.withCString { kPtr in
                v.withCString { vPtr in
                    _ = envi_mac_add_macro(h, kPtr, vPtr)
                }
            }
        }
    }
}

@main
enum EnViMenuBarEntry {
    @MainActor
    static var sharedDelegate: EnViMenuBarAppDelegate?

    @MainActor
    static func main() {
        let app = NSApplication.shared
        let delegate = EnViMenuBarAppDelegate()
        sharedDelegate = delegate
        app.delegate = delegate
        app.setActivationPolicy(.accessory)
        app.mainMenu = editMenu()
        app.run()
    }

    /// Không có menu Sửa thì Cmd+C / V / X / A không ăn trong ô nhập của Cài đặt.
    private static func editMenu() -> NSMenu {
        let edit = NSMenu(title: "Edit")
        edit.addItem(withTitle: "Undo", action: Selector(("undo:")), keyEquivalent: "z")
        edit.addItem(withTitle: "Cut", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        edit.addItem(withTitle: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        edit.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        edit.addItem(withTitle: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        let root = NSMenuItem()
        root.submenu = edit
        let bar = NSMenu()
        bar.addItem(root)
        return bar
    }
}
