// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Tự cập nhật ngầm có kiểm chữ ký Ed25519, hành động menu, Cài đặt, Clipboard và LaunchAgent.

import ApplicationServices
import Cocoa
import CryptoKit

extension EnViMenuBarAppDelegate {
    @objc func toggleVietnamese() {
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

    @objc func selectTelex() { config.method = 0; applyAndSave() }
    @objc func selectVni() { config.method = 1; applyAndSave() }
    @objc func selectViqr() { config.method = 2; applyAndSave() }

    @objc func transformClipboard(_ sender: NSMenuItem) {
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

    @objc func openAccessibilitySettings() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
            NSWorkspace.shared.open(url)
        }
    }

    func isNewerVersion(_ remote: String, than local: String) -> Bool {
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

    func reportUpdate(_ text: String, isBusy: Bool, color: NSColor) {
        // Không bao giờ bật NSAlert cướp tiêu điểm: chỉ hiện chữ trạng thái khi cửa sổ Cài đặt đang mở.
        if let window = prefsWindow {
            window.setUpdateStatus(text, isBusy: isBusy, color: color)
        }
        if !isBusy { updateNeedsAnswer = false }
    }

    func checkForUpdates(silent: Bool) {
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
        // Dùng chuyển hướng github.com/releases/latest (Accept: application/json) thay cho api.github.com
        // để không bao giờ dính giới hạn 60 req/giờ trên IP văn phòng dùng chung.
        guard let url = URL(string: "https://github.com/npst6/EnVi/releases/latest") else { return }
        var req = URLRequest(url: url)
        req.timeoutInterval = 8
        req.setValue("EnVi-AutoUpdater", forHTTPHeaderField: "User-Agent")
        req.setValue("application/json", forHTTPHeaderField: "Accept")

        // Use an ephemeral URLSession (zero disk/SQLite cache) with strict TLS 1.2+
        let cfg = URLSessionConfiguration.ephemeral
        cfg.urlCache = nil
        cfg.requestCachePolicy = .reloadIgnoringLocalCacheData
        cfg.tlsMinimumSupportedProtocolVersion = .TLSv12
        let session = URLSession(configuration: cfg)
        session.dataTask(with: req) { [weak self] data, response, err in
            defer { session.finishTasksAndInvalidate() }
            guard let self = self else { return }
            let currentVer = (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String) ?? "1.0.8"
            // Dùng `lang` đã chụp trên luồng chính để tránh data race đọc `self.config` từ luồng mạng nền.
            let curLang = lang
            let jsonTag = data
                .flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] }
                .flatMap { $0["tag_name"] as? String }
            let urlTag = response?.url?.lastPathComponent
            let resolvedTag = [jsonTag, urlTag].compactMap { $0 }.first {
                $0.range(of: #"^v[0-9]+\.[0-9]+\.[0-9]+$"#, options: .regularExpression) != nil
            }
            guard err == nil, let tagName = resolvedTag else {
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

            // Kiểm tra trực tiếp SHA256SUMS.txt + SHA256SUMS.sig (0% dính rate limit api.github.com):
            // chỉ mời cập nhật khi đã có DMG macOS và chữ ký Ed25519 64 byte.
            var hasDmg = false
            if self.isNewerVersion(tagName, than: currentVer) {
                let base = "https://github.com/npst6/EnVi/releases/download/\(tagName)"
                if let sumsData = self.download("\(base)/SHA256SUMS.txt"),
                   let sigData = self.download("\(base)/SHA256SUMS.sig"),
                   sigData.count == 64,
                   let sumsText = String(data: sumsData, encoding: .utf8),
                   sumsText.contains(Self.macDmgName) {
                    hasDmg = true
                }
            }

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

    func panicResetAll() {
        ctrlShiftResetGen &+= 1
        publishTapState()
        notifyRustFocus(bundleId: activeBundleId, isRemoteBrowser: isRemoteBrowserCached)
    }

    @objc func checkForUpdatesManually() {
        checkForUpdates(silent: false)
    }

    @objc func installPendingUpdate() {
        guard !pendingUpdateTag.isEmpty else {
            checkForUpdates(silent: false)
            return
        }
        updateNeedsAnswer = true
        runAutoUpdateInstaller(tagName: pendingUpdateTag)
    }

    /// Tự cài rồi mở lại, không hỏi (anh Tùng chốt 25/12/2026). Chỉ làm khi đã ngơi tay 15 giây để không cắt
    /// ngang chữ đang gõ, và khi không phải hỏi mật khẩu quản trị. Hỏng tạm thời thì 10 phút sau thử lại.
    func installUpdateWhenIdle() {
        guard !pendingUpdateTag.isEmpty, Date() >= autoRetryAfter, !isUpdating, prefsWindow == nil,
              CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: .keyDown) > 15,
              CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: .leftMouseDown) > 15,
              isAppWritable else { return }
        autoRetryAfter = Date().addingTimeInterval(600)
        updateNeedsAnswer = false
        runAutoUpdateInstaller(tagName: pendingUpdateTag)
    }

    var isAppWritable: Bool {
        let fm = FileManager.default
        let appPath = "/Applications/EnVi.app"
        return fm.isWritableFile(atPath: "/Applications")
            && (!fm.fileExists(atPath: appPath) || fm.isWritableFile(atPath: appPath))
    }

    /// Nếu `/Applications/EnVi.app` (hoặc `/Applications`) không ghi được bằng quyền hiện tại (vd từng cài bằng root),
    /// xin quyền quản trị đúng một lần để lần này và mọi lần tự cập nhật sau thay app không cần hỏi lại.
    func ensureAppIsUpdatable() -> Bool {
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

    func setUpdateFailed(_ vi: String, _ en: String) {
        DispatchQueue.main.async {
            self.isUpdating = false
            self.rebuildMenu()
            self.reportUpdate(EnViL10n.t(self.config.uiLanguage, vi: vi, en: en), isBusy: false, color: .systemOrange)
        }
    }

    func runAutoUpdateInstaller(tagName: String) {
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

    func download(_ address: String) -> Data? {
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

    func signatureOK(tag: String, sums: Data, sig: Data, sha: String) -> Bool {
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
    func downloadVerifyInstall(tagName: String) {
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

    @objc func openPreferences() {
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
            escRestoreRaw: config.escRestoreRaw,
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
                self.config.escRestoreRaw = st.escRestoreRaw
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
                    envi_mac_set_esc_restore_raw(h, st.escRestoreRaw ? 1 : 0)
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
    func convertClipboardCharset(mode: UInt8) -> Bool {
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
    @objc func saveTypingReport() {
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

    @objc func exportDiagnostics() {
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

    var launchAgentURL: URL {
        URL(fileURLWithPath: NSHomeDirectory())
            .appendingPathComponent("Library/LaunchAgents/io.github.npst6.EnVi.plist")
    }

    func isLaunchAtLoginEnabled() -> Bool {
        FileManager.default.fileExists(atPath: launchAgentURL.path)
    }

    func setLaunchAtLogin(_ enabled: Bool) {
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

    @objc func toggleLaunchAtLogin() {
        setLaunchAtLogin(!isLaunchAtLoginEnabled())
        rebuildMenu()
    }

    @objc func quitApp() {
        NSApp.terminate(nil)
    }

    func applyAndSave() {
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

    func loadMacrosIntoEngine() {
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
