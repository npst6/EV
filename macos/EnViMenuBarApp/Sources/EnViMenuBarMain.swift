// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import ApplicationServices
import Carbon
import Cocoa
import CryptoKit
import Darwin

// Per-process random synthetic event nonce (prevents static tag spoofing across processes).
let ENVI_SYNTHETIC_TAG: Int64 = Int64(((UInt32(bitPattern: getpid()) &* 2_654_435_761) ^ arc4random()) | 1)

final class EnViMenuBarAppDelegate: NSObject, NSApplicationDelegate {
    enum ToggleHotkeyKind: UInt8 {
        case ctrlShift = 0
        case optZ = 1
        case ctrlShiftE = 2
        case cmdShiftE = 3
        case ctrlOptE = 4
        case optShift = 5

        static func from(_ raw: String) -> ToggleHotkeyKind {
            switch raw {
            case "opt+shift", "alt+shift": return .optShift
            case "opt+z": return .optZ
            case "ctrl+shift+e": return .ctrlShiftE
            case "cmd+shift+e": return .cmdShiftE
            case "ctrl+opt+e": return .ctrlOptE
            default: return .ctrlShift
            }
        }
    }

    struct TapStateSnapshot {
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
        /// Bản chụp trạng thái quyền Trợ năng từ luồng chính, tránh gọi `AXIsProcessTrusted()` trên `tapThread`.
        var isTrusted: Bool = true
        var ctrlShiftResetGen: UInt64 = 0
        var focusEpoch: UInt64 = 0
    }

    var statusItem: NSStatusItem?
    var handle: OpaquePointer?
    let engineLock = PriorityLock()
    let tapStateLock = PriorityLock()
    /// Bộ nghe phụ: thấy phím lọt qua lúc bộ bắt phím chính bị macOS ngắt.
    var listenTap: CFMachPort?
    var tapState = TapStateSnapshot()
    /// Ô đang gõ có gợi ý tự điền hay không; dò ở đầu mỗi từ, đọc / ghi dưới `tapStateLock`.
    var suggestionField = SuggestionField.none
    var suggestionElement: AXUIElement?
    /// Trạng thái có phần gợi ý đang bôi đen hay không (đọc ở nền trên `suggestionQueue`, 0 IPC trên `tapThread`).
    var suggestionHasSelection = false
    var rivals: [NSRunningApplication] = []
    var rivalQuits: [String: [Date]] = [:]
    /// Đã bảo thoát, đang chờ: không tính thêm lượt cho cùng một tiến trình.
    var quittingRivals: Set<pid_t> = []
    var watchdogTicks = 0
    var deliveryWatch = KeyDeliveryWatch()
    /// Mọi phím tap nhận được, kể cả phím sẽ cho đi thẳng. Giữ bởi `tapStateLock`.
    var keysDelivered: UInt64 = 0
    /// App đang giữ bàn phím quá lâu; rỗng là không có.
    var keyboardHolder = ""
    var lastDeliveryNote = ""
    /// App vừa ở trước mặt; khóa bàn phím phát hiện lúc chuyển app là do app này.
    var frontPid: pid_t = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
    let suggestionQueue = DispatchQueue(label: "io.github.npst6.ev.suggestion", qos: .userInteractive)
    /// Chỉ luồng bắt phím dùng.
    var typingWord = false
    var probedGen: UInt64 = 0
    var tapThread: Thread?
    var tapRunLoop: CFRunLoop?
    /// Bộ hẹn giờ giữ ấm RAM trên `tapRunLoop`, cần hủy trước khi dừng luồng cũ.
    var warmTimer: CFRunLoopTimer?
    /// Đèn hiệu báo `tapThread` cũ đã thoát hoàn toàn, chặn 2 luồng chạy chồng khi `reconnectTap`.
    var tapExitSem: DispatchSemaphore?
    /// Cờ chống gọi lồng `reconnectTap` trên luồng chính.
    var isReconnectingTap = false
    var latencyActivity: NSObjectProtocol?
    var cachedBadgeImages: [String: NSImage] = [:]
    var config: EnViMenuConfig = EnViMenuConfig.load()
    var eventTap: CFMachPort?
    var runLoopSource: CFRunLoopSource?
    var eventSource: CGEventSource?
    var watchdogTimer: Timer?
    /// Chỉ luồng bắt phím đọc / ghi hai mốc này.
    var callbackStart: UInt64 = 0
    var lastSlowLog: UInt64 = 0
    /// App người dùng đang gõ (bỏ qua cửa sổ của EnVi).
    var typingBundleId = ""
    var wasTrusted = true
    /// Người dùng vừa tự bấm kiểm tra / cài: kết quả phải hiện ra kể cả khi cửa sổ cài đặt đóng.
    var updateNeedsAnswer = false
    /// Mốc sớm nhất được tự thử cài lại nếu lần trước lỗi mạng (tránh khóa vĩnh viễn một bản).
    var autoRetryAfter = Date.distantPast
    var autoUpdateTimer: Timer?
    var prefsWindow: EnViPreferencesWindowController?
    var activeBundleId: String = ""
    let launchTime = Date()
    var isRemoteBrowserCached: Bool = false
    var isNativeRemoteCached: Bool = false
    var isBrowserCached: Bool = false
    var isBypassAppCached: Bool = false
    var isLowPowerCached: Bool = ProcessInfo.processInfo.isLowPowerModeEnabled
    var isMacBuiltinVnCached: Bool = false
    var activeRemoteHostTitle: String = ""
    var knownRemoteTitles: Set<String> = []
    var lastLocalTab = (key: "", at: Date.distantPast)
    var lastRemoteCheck = Date.distantPast
    /// Hai số đếm này do `engineLock` giữ.
    var recallRequest: UInt64 = 0
    var keysSeen: UInt64 = 0
    /// Esc, Home, End, Page Up / Down, xóa tới, bốn mũi tên.
    static let caretKeys: Set<UInt16> = [53, 115, 119, 116, 121, 117, 123, 124, 125, 126]
    var axObserver: AXObserver?
    var axObservedPid: pid_t = 0
    var axObservedWindow: AXUIElement?
    var mouseMonitor: Any?
    var ownMouseMonitor: Any?
    var pendingCtrlShiftToggle = false
    var lastCtrlShiftResetGen: UInt64 = 0
    var ctrlShiftResetGen: UInt64 = 0
    var currentFocusEpoch: UInt64 = 0
    let remoteCheckQueue = DispatchQueue(label: "io.github.npst6.ev.remote-check", qos: .userInteractive)
    var ctrlShiftDownAt: TimeInterval = 0
    let eventLogQueue = DispatchQueue(label: "io.github.npst6.ev.event-log", qos: .utility)
    var isCheckingUpdates: Bool = false
    var isUpdating: Bool = false
    var pendingUpdateTag: String = ""
    static let macDmgName = "EnVi-macos-arm64.dmg"

    static let reopenNotification = Notification.Name("io.github.npst6.EV.openPreferences")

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
        // Always-on silent background auto-update: check 5s after launch and every 15 minutes
        // (with 90s coalesced tolerance = 0.0% idle CPU, TLS 1.2, bản tải về luôn phải đúng chữ ký).
        config.autoUpdate = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 5.0) { [weak self] in
            self?.checkForUpdates(silent: true)
        }
        autoUpdateTimer?.invalidate()
        let updTimer = Timer.scheduledTimer(withTimeInterval: 900, repeats: true) { [weak self] _ in
            self?.checkForUpdates(silent: true)
        }
        updTimer.tolerance = 90
        autoUpdateTimer = updTimer
        // Timer độc lập với `eventTap` để tự cài bản mới ngay cả khi người dùng chưa cấp quyền Trợ năng.
        let idleUpd = Timer.scheduledTimer(withTimeInterval: 10.0, repeats: true) { [weak self] _ in
            self?.installUpdateWhenIdle()
        }
        idleUpd.tolerance = 3.0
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
        if let timer = warmTimer {
            CFRunLoopTimerInvalidate(timer)
            warmTimer = nil
        }
        let prevSem = tapExitSem
        tapExitSem = nil
        if let rl = tapRunLoop {
            tapRunLoop = nil
            CFRunLoopStop(rl)
        }
        if let sem = prevSem {
            _ = sem.wait(timeout: .now() + 0.25)
        }
        engineLock.lock()
        if let h = handle {
            envi_mac_free(h)
            handle = nil
        }
        engineLock.unlock()
    }

    func setupStatusBar() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        // Ghim ổn định biểu tượng V/E trên thanh menu macOS qua các lần mở lại và cập nhật.
        item.autosaveName = "io.github.npst6.EnVi.status"
        item.isVisible = true
        self.statusItem = item
        updateStatusIcon()
        rebuildMenu()
    }

    func makeStatusBarBadge(vietnamese: Bool) -> NSImage {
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

    func makeWarningStatusBadge() -> NSImage {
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

    func updateStatusIcon() {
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

    var keyboardHeldText: String {
        EnViL10n.t(
            config.uiLanguage,
            vi: "Bàn phím bị khóa nên chưa gõ được tiếng Việt",
            en: "The keyboard is locked, so Vietnamese typing is paused"
        )
    }

    var keyboardHeldHint: String {
        EnViL10n.t(
            config.uiLanguage,
            vi: "Có thể do \(keyboardHolder) còn mở ô mật khẩu. Bấm để mở \(keyboardHolder)",
            en: "\(keyboardHolder) may still have a password field open. Click to open \(keyboardHolder)"
        )
    }

    /// Chỉ app đã bật mới nhả được khóa, EnVi không tắt thay được (thử 25/12/2026): đưa người dùng về đúng app đó.
    @objc func openKeyboardHolder() {
        guard let pid = deliveryWatch.lockStarter else { return }
        NSRunningApplication(processIdentifier: pid)?.activate(options: [])
    }

    @discardableResult
    func checkKeyboardLock() -> KeyDeliveryWatch.LockChange {
        let change = deliveryWatch.noteLock(isOn: IsSecureEventInputEnabled(), front: frontPid)
        switch change {
        case .none: break
        case .began: logEvent("khoa-ban-phim-bat-\(KeyDeliveryWatch.appName(frontPid))")
        case .ended: logEvent("khoa-ban-phim-nha")
        }
        return change
    }

    /// Chạy mỗi nhịp canh 3 giây trên luồng chính.
    func checkKeyDelivery() {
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

    func reconnectTap(rebuild: Bool) {
        guard let tap = eventTap, wasTrusted, !isReconnectingTap else { return }
        // Phím đã lọt không qua bộ lõi: quên từ dở để không sửa nhầm chữ.
        notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemoteBrowserCached)
        guard rebuild else {
            CGEvent.tapEnable(tap: tap, enable: false)
            CGEvent.tapEnable(tap: tap, enable: true)
            return
        }
        isReconnectingTap = true
        defer { isReconnectingTap = false }
        if let timer = warmTimer {
            CFRunLoopTimerInvalidate(timer)
            warmTimer = nil
        }
        CFMachPortInvalidate(tap)
        if let listen = listenTap { CFMachPortInvalidate(listen) }
        listenTap = nil
        eventTap = nil
        runLoopSource = nil
        // Chờ luồng cũ thoát hẳn (tối đa 250 ms) trước khi mở luồng mới để không bao giờ chạy chồng 2 tapThread.
        let prevSem = tapExitSem
        tapExitSem = nil
        if let loop = tapRunLoop {
            tapRunLoop = nil
            CFRunLoopStop(loop)
        }
        if let sem = prevSem {
            _ = sem.wait(timeout: .now() + 0.25)
        }
        tapThread = nil
        startEventTap(promptIfUntrusted: false)
    }

    func rebuildMenu() {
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
    static func editMenu() -> NSMenu {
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
