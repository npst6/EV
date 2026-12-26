// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Bắt phím thời gian thực qua CGEventTap, xử lý phím nóng và chèn chữ Unicode trên macOS.

import ApplicationServices
import Carbon
import Cocoa
import Darwin

extension EnViMenuBarAppDelegate {
    func startEventTap(promptIfUntrusted: Bool) {
        // Đã có tap đang hoạt động thì không khởi tạo chồng luồng thứ hai.
        guard self.eventTap == nil else { return }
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
        let exitSem = DispatchSemaphore(value: 0)
        self.tapExitSem = exitSem
        let thread = Thread { [weak self] in
            // Bộ lõi giữ ấm thuộc quyền sở hữu độc quyền của đúng luồng này; tự giải phóng
            // sau khi CFRunLoopRun() thoát nên tuyệt đối không bao giờ UAF hay race giữa 2 luồng.
            let localWarm = envi_mac_new(0, 1)
            defer {
                if let h = localWarm { envi_mac_free(h) }
                exitSem.signal()
            }
            guard let self = self else { return }
            let rl = CFRunLoopGetCurrent()
            self.tapRunLoop = rl
            CFRunLoopAddSource(rl, source, .commonModes)
            CGEvent.tapEnable(tap: tap, enable: true)
            Self.makeThreadRealtime()
            self.startListenTap(on: rl)
            self.startKeepingWarm(on: rl, warmHandle: localWarm)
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
                // Quyền bị thu hồi hoặc vừa cấp lại giữa chừng: cập nhật bản chụp cho `tapThread`, biểu tượng và menu.
                self.wasTrusted = trusted
                self.publishTapState()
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
    func isCleanModifierTap() -> Bool {
        let held = ProcessInfo.processInfo.systemUptime - ctrlShiftDownAt
        guard held < 1.0 else { return false }
        return [CGEventType.keyDown, .leftMouseDown, .scrollWheel].allSatisfy {
            CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: $0) > held
        }
    }

    /// Ghi lý do bộ gõ đổi trạng thái để lần ra lỗi chập chờn. Chỉ thời điểm, lý do, mã app:
    /// KHÔNG ghi phím hay chữ đã gõ. Nằm trên máy, tự xóa khi quá 200 KB.
    func logEvent(_ reason: String) {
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

    func handleCGEvent(proxy: CGEventTapProxy, type: CGEventType, event: CGEvent) -> Unmanaged<CGEvent>? {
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
    static func makeThreadRealtime() {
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
    func startListenTap(on loop: CFRunLoop?) {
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

    /// Chỉ gọi trên luồng bắt phím (0 Mach IPC: dùng bản chụp `isTrusted` từ luồng chính).
    func reviveTapIfDisabled() {
        let snap = readTapState()
        guard let tap = eventTap, !CGEvent.tapIsEnabled(tap: tap), snap.isTrusted else { return }
        CGEvent.tapEnable(tap: tap, enable: true)
        // Phím đã lọt không qua bộ lõi: quên từ dở để không sửa nhầm chữ.
        notifyRustFocus(bundleId: snap.activeBundleId, isRemoteBrowser: snap.isRemoteBrowser)
        logEvent("tap-bi-tat-bat-lai-ngay")
    }

    /// Máy thiếu RAM thì macOS đẩy app ít chạy ra ổ cứng; phím kế tiếp phải chờ nạp lại. Đo 25/12/2026:
    /// 20,2 / 21,2 MB của EnVi nằm ngoài RAM lúc người dùng gõ ra chữ thô. Mỗi 2 giây gõ thử một câu
    /// cố định trên bộ lõi phụ, ngay luồng bắt phím, để đường xử lý phím không bị đẩy ra.
    func startKeepingWarm(on loop: CFRunLoop?, warmHandle: OpaquePointer?) {
        if let h = warmHandle { envi_mac_set_legacy_mode(h, 1) }
        let timer = CFRunLoopTimerCreateWithHandler(nil, CFAbsoluteTimeGetCurrent() + 2, 2, 0, 0) { [weak self] _ in
            guard let self = self else { return }
            self.reviveTapIfDisabled()
            guard let h = warmHandle else { return }
            for scalar in "nguwowfi ddawngj test ".unicodeScalars {
                let res = envi_mac_handle_key(h, scalar == " " ? 49 : 0, 0, scalar.value, 0, 0, 0)
                if res.text_utf8 != nil { envi_mac_free_string(res.text_utf8) }
            }
            // Chỉ tạo rồi bỏ, không gửi đi.
            _ = CGEvent(keyboardEventSource: self.eventSource, virtualKey: 0x33, keyDown: true)
            _ = self.readTapState()
        }
        CFRunLoopTimerSetTolerance(timer, 1)
        self.warmTimer = timer
        CFRunLoopAddTimer(loop, timer, .commonModes)
    }

    /// macOS chờ quá hạn thì tự thả phím gốc ra; lúc đó còn chèn chữ là thành "tốtoos".
    var isCallbackTooLate: Bool {
        DispatchTime.now().uptimeNanoseconds - callbackStart > 800_000_000
    }

    func handleCGEventInner(proxy: CGEventTapProxy, type: CGEventType, event: CGEvent) -> Unmanaged<CGEvent>? {
        let snap = readTapState()
        if snap.ctrlShiftResetGen != lastCtrlShiftResetGen {
            lastCtrlShiftResetGen = snap.ctrlShiftResetGen
            pendingCtrlShiftToggle = false
        }
        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
            // Quyền Trợ năng bị thu hồi mà vẫn bật lại tap thì bàn phím có thể kẹt; dùng bản chụp `snap.isTrusted` (0 IPC).
            if let tap = eventTap, snap.isTrusted {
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
            let hasOpt = flags.contains(.maskAlternate)
            let hasCmd = flags.contains(.maskCommand)
            if snap.toggleHotkeyKind == .ctrlShift {
                let hasOther = hasOpt || hasCmd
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
            } else if snap.toggleHotkeyKind == .optShift {
                let hasOther = hasCtrl || hasCmd
                if hasOpt && hasShift && !hasOther {
                    if !pendingCtrlShiftToggle { ctrlShiftDownAt = ProcessInfo.processInfo.systemUptime }
                    pendingCtrlShiftToggle = true
                } else if pendingCtrlShiftToggle && !hasOpt && !hasShift && !hasOther {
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
        case .ctrlShift, .optShift: false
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
        // Thoát sớm 0 µs cho mọi tổ hợp Cmd+* và Ctrl+* (Cmd+C/V/X/A/Z, Ctrl+C/V, Ctrl+Shift+C/V
        // trong Terminal/Linux/VS Code, Ctrl+Opt+* không phải hotkey) để không bao giờ cản copy/dán 2 chiều.
        if isCmd || isCtrl {
            if snap.isBrowser {
                let isTabNav = (isCtrl && keyCode == 48)
                    || (isCmd && (keyCode == 17 || keyCode == 13 || keyCode == 37 || (keyCode >= 18 && keyCode <= 29)))
                    || (isCmd && isOpt && (keyCode == 123 || keyCode == 124))
                if isTabNav {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) { [weak self] in
                        self?.refreshRemoteBrowserAsync()
                    }
                }
            }
            notifyRustFocus(bundleId: snap.activeBundleId, isRemoteBrowser: snap.isRemoteBrowser)
            return Unmanaged.passUnretained(event)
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

        // Giữ lì bất kỳ phím nào (kể cả Backspace/Delete để xóa cả đoạn nhầm) hoặc công cụ khác bơm
        // nhiều ký tự trong một sự kiện: xóa sạch bộ đệm để không lệch pha với màn hình khi gõ tiếp.
        if isRepeat || actualLen > 1 {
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
        if letter { refreshSuggestionSelection() }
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
        if !isShift && keyCode != 51 && (isOpt || Self.caretKeys.contains(keyCode)) { recallTextSoon() }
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
            let clearing = suggestionNeedsClearing()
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

    func currentSuggestionField() -> (SuggestionField, AXUIElement?) {
        tapStateLock.lock()
        defer { tapStateLock.unlock() }
        return (suggestionField, suggestionElement)
    }

    func suggestionNeedsClearing() -> Bool {
        tapStateLock.lock()
        defer { tapStateLock.unlock() }
        return SuggestionPolicy.needsClearing(suggestionField, hasSelection: suggestionHasSelection)
    }

    /// Trang chỉ bôi đen gợi ý sau khi đã nhận phím, nên đọc lại sớm ở 3 nhịp ngắn (kịp tốc độ gõ dồn 30 ms).
    func refreshSuggestionSelection() {
        for delay in [0.004, 0.012, 0.025] {
            suggestionQueue.asyncAfter(deadline: .now() + delay) { [weak self] in
                guard let self = self else { return }
                let (field, element) = self.currentSuggestionField()
                guard field == .webInput, let element else { return }
                let selected = (SuggestionProbe.selectedLength(element) ?? 0) > 0
                self.tapStateLock.lock()
                self.suggestionHasSelection = selected
                self.tapStateLock.unlock()
            }
        }
    }

    /// Chạy ở phím đầu của từ trên hàng đợi nền: đọc luôn trạng thái bôi đen gợi ý để `tapThread` không bao giờ gọi AX IPC.
    func probeSuggestionField(inBrowser: Bool) {
        suggestionQueue.async { [weak self] in
            let (field, element) = SuggestionProbe.current(inBrowser: inBrowser)
            let hasSelection = (field != .none) && ((element.flatMap(SuggestionProbe.selectedLength) ?? 0) > 0)
            guard let self = self else { return }
            self.tapStateLock.lock()
            let changed = self.suggestionField != field
            self.suggestionField = field
            self.suggestionElement = element
            self.suggestionHasSelection = hasSelection
            self.tapStateLock.unlock()
            if changed, field != .none, field != .webInput { self.logEvent("o-co-goi-y-\(field)") }
        }
    }

    /// Người dùng bấm Delete khi gợi ý đang bôi đen: đọc trạng thái đã cache ở nền (0 Mach IPC trên `tapThread`)
    /// và làm mới bất đồng bộ cho lần xóa tiếp theo.
    func deleteOnlyRemovesSuggestion(_ snap: TapStateSnapshot) -> Bool {
        tapStateLock.lock()
        let field = suggestionField
        let element = suggestionElement
        let hasSelection = suggestionHasSelection
        // Sau 1 phím Delete, giả định phần gợi ý đã mất để phím Delete kế tiếp xóa chữ thật bình thường.
        suggestionHasSelection = false
        tapStateLock.unlock()
        guard field != .none else { return false }
        if let el = element {
            suggestionQueue.async { [weak self] in
                let len = SuggestionProbe.selectedLength(el) ?? 0
                guard let self = self else { return }
                self.tapStateLock.lock()
                self.suggestionHasSelection = len > 0
                self.tapStateLock.unlock()
            }
        }
        if hasSelection {
            notifyRustFocus(bundleId: snap.activeBundleId, isRemoteBrowser: snap.isRemoteBrowser)
            return true
        }
        return false
    }

    /// Ánh xạ mã phím ảo `kVK_ANSI_*` của macOS sang ký tự ASCII khi ứng dụng điều khiển từ xa
    /// (Chrome Remote Desktop / RustDesk / AnyDesk / VNC) phát sự kiện `CGEvent` không kèm `unicodeString`.
    static func fallbackAsciiScalar(keyCode: UInt16, upper: Bool) -> UInt32 {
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


    func injectBackspacesAndText(proxy: CGEventTapProxy, backspaces: Int, text: String, isLowPower: Bool, clearingSuggestion: Bool = false) {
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
            let isSpace = units == [0x20]
            var units = units
            for isDown in [true, false] {
                let vk: CGKeyCode = isNewline ? 0x24 : (isSpace ? 0x31 : 0x2A)
                guard let item = CGEvent(keyboardEventSource: src, virtualKey: vk, keyDown: isDown)
                else { continue }
                // Shift+Return: trong khung chat, Return trần sẽ gửi đi tin nhắn đang soạn dở.
                item.flags = isNewline ? .maskShift : []
                item.setIntegerValueField(.eventSourceUserData, value: ENVI_SYNTHETIC_TAG)
                if !isNewline && !isSpace {
                    item.keyboardSetUnicodeString(stringLength: units.count, unicodeString: &units)
                }
                item.tapPostEvent(proxy)
            }
        }
    }

    static let nativeRemoteKeywords: [String] = [
        "rustdesk", "anydesk", "teamviewer", "com.microsoft.rdc", "vnc", "parsec", "splashtop",
        "nomachine", "moonlight", "screensharing", "todesk", "sunlogin", "utm",
        "vmware", "parallels", "virtualbox", "ultraviewer", "deskin", "citrix",
        "jumpdesktop", "royaltsx",
    ]

}
