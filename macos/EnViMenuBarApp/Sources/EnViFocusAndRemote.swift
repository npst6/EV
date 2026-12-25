// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Theo dõi tiêu điểm ứng dụng, bộ gõ đối thủ, phiên điều khiển từ xa và AXObserver trên macOS.

import ApplicationServices
import Carbon
import Cocoa

extension EnViMenuBarAppDelegate {
    func observeAppFocus() {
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
    func caretMayHaveMoved() {
        ctrlShiftResetGen &+= 1
        publishTapState()
        notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemoteBrowserCached)
    }

    var rivalNames: String {
        rivals.map { $0.localizedName ?? "?" }.joined(separator: ", ")
    }

    func checkRivals() {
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
    func quitRival(_ app: NSRunningApplication) {
        logEvent("tat-bo-go-khac")
        quittingRivals.insert(app.processIdentifier)
        app.terminate()
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.0) { [weak self] in
            guard !app.isTerminated else { return }
            self?.logEvent("ep-tat-bo-go-khac")
            app.forceTerminate()
        }
    }

    @objc func quitRivalsFromMenu() {
        rivals.forEach(quitRival)
    }

    func syncFocus(bundleId: String) {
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
    func publishTapState() {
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
            isTrusted: wasTrusted,
            ctrlShiftResetGen: ctrlShiftResetGen,
            focusEpoch: currentFocusEpoch
        )
        tapState = snap
        tapStateLock.unlock()
        engineLock.lock()
        if let h = handle { envi_mac_set_macros_only(h, snap.macrosOnly ? 1 : 0) }
        engineLock.unlock()
    }

    func readTapState() -> TapStateSnapshot {
        tapStateLock.lock()
        let snap = tapState
        tapStateLock.unlock()
        return snap
    }

    /// Kiểm tra bộ gõ tiếng Việt có sẵn của macOS (`com.apple.inputmethod.VietnameseIM*`) có đang bật không
    /// để EnVi tự động nhường (`PassThrough` 0 µs), tránh xung đột ngay trên máy.
    func refreshMacInputSourceState() {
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
    func quickCheckBrowserTitle(pid: pid_t) -> (Bool, String) {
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

    func effectiveRemoteMode() -> UInt8 {
        // 0 = PassThroughToRemote (default: yield to remote IME), 1 = LocalSafeCommit (compose locally for remote hosts without VN IME)
        return config.remoteMode == 1 ? 1 : 0
    }

    /// Con trỏ vừa nhảy chỗ: chờ app dời xong rồi đọc chữ trước nó cho bộ lõi. Đọc hai lần phải giống
    /// nhau (app chậm còn báo chỗ cũ), và bỏ nếu trong lúc đó đã có phím mới.
    func recallTextSoon() {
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

    func notifyRustFocus(bundleId: String, isRemoteBrowser: Bool) {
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

    func isBrowserBundle(_ bundleId: String) -> Bool {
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

    func refreshRemoteBrowserAsync(attempt: Int = 0, confirmed: Bool = false) {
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

    func setRemoteTab(_ isRemote: Bool, title: String) {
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

    func detachBrowserTitleObserver() {
        if let obs = axObserver {
            CFRunLoopRemoveSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(obs), .defaultMode)
            axObserver = nil
            axObservedPid = 0
            axObservedWindow = nil
        }
    }

    func attachWindowTitleNotification(obs: AXObserver, pid: pid_t) {
        let appElem = AXUIElementCreateApplication(pid)
        AXUIElementSetMessagingTimeout(appElem, 0.05)
        var winObj: CFTypeRef?
        guard AXUIElementCopyAttributeValue(appElem, kAXFocusedWindowAttribute as CFString, &winObj) == .success,
              let winElem = winObj,
              CFGetTypeID(winElem) == AXUIElementGetTypeID() else {
            return
        }
        let axWin = unsafeBitCast(winElem, to: AXUIElement.self)
        let refcon = Unmanaged.passUnretained(self).toOpaque()
        if let prevWin = axObservedWindow {
            AXObserverRemoveNotification(obs, prevWin, kAXTitleChangedNotification as CFString)
        }
        AXObserverAddNotification(obs, axWin, kAXTitleChangedNotification as CFString, refcon)
        axObservedWindow = axWin
    }

    func attachBrowserTitleObserverIfNeeded(bundleId: String) {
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


    func extractAXString(_ elem: AXUIElement, attr: String) -> String? {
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

    static func stripBrowserSuffix(_ title: String) -> String {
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

    func rememberRemoteTitle(_ title: String) {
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
    func queryBrowserRemoteTab(pid: pid_t) -> (RemoteTab.Kind, String) {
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


    func isNativeRemoteBundle(_ bundleId: String) -> Bool {
        let lower = bundleId.lowercased()
        return Self.nativeRemoteKeywords.contains { lower.contains($0) }
    }

}
