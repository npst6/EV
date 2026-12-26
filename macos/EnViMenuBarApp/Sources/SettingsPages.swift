// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Năm trang của cửa sổ Cài đặt.

import SwiftUI

enum SettingsPage: Int, CaseIterable, Identifiable {
    case typing, shortcuts, apps, system, about

    var id: Int { rawValue }

    var symbol: String {
        switch self {
        case .typing: "keyboard.fill"
        case .shortcuts: "text.badge.plus"
        case .apps: "square.grid.2x2.fill"
        case .system: "gearshape.fill"
        case .about: "info.circle.fill"
        }
    }

    var color: Color {
        switch self {
        case .typing: .blue
        case .shortcuts: .indigo
        case .apps: .green
        case .system: .gray
        case .about: .teal
        }
    }

    func title(_ model: SettingsModel) -> String {
        switch self {
        case .typing: model.L("Gõ phím", "Typing")
        case .shortcuts: model.L("Gõ tắt", "Shortcuts")
        case .apps: model.L("Ứng dụng", "Apps")
        case .system: model.L("Hệ thống", "System")
        case .about: model.L("Thông tin", "About")
        }
    }
}

struct SettingsRoot: View {
    @ObservedObject var model: SettingsModel

    var body: some View {
        VStack(spacing: 0) {
            // Cài đặt v2 đồng bộ 3 hệ: thanh đầu gọn + 5 Tab ngang viên thuốc trên cùng (584×468).
            VStack(spacing: 10) {
                HStack(spacing: 8) {
                    Image(nsImage: NSApp.applicationIconImage)
                        .resizable()
                        .frame(width: 24, height: 24)
                    Text("EnVi v\(Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")")
                        .font(.system(size: 14, weight: .semibold))
                    Spacer()
                    HStack(spacing: 5) {
                        Circle()
                            .fill(Color.green)
                            .frame(width: 7, height: 7)
                        Text(model.L("Đang hoạt động", "Active"))
                            .font(.system(size: 11))
                            .foregroundStyle(.secondary)
                    }
                }
                // Thanh 5 Tab ngang dạng viên thuốc bằng nút SwiftUI thật (giống hệt Windows & Linux).
                HStack(spacing: 3) {
                    ForEach(SettingsPage.allCases) { page in
                        let selected = (model.page ?? .typing) == page
                        Button {
                            model.page = page
                        } label: {
                            Text(page.title(model))
                                .font(.system(size: 12, weight: selected ? .semibold : .regular))
                                .foregroundStyle(selected ? Color.white : Color.primary)
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 6)
                                .background(
                                    RoundedRectangle(cornerRadius: 6, style: .continuous)
                                        .fill(selected ? Color.accentColor : Color.clear)
                                )
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(3)
                .background(
                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .fill(Color.primary.opacity(0.06))
                )
            }
            .padding(.horizontal, 16)
            .padding(.top, 10)
            .padding(.bottom, 10)
            .background(.bar)
            Divider()
            Group {
                switch model.page ?? .typing {
                case .typing: TypingPage(model: model)
                case .shortcuts: ShortcutsPage(model: model)
                case .apps: AppsPage(model: model)
                case .system: SystemPage(model: model)
                case .about: AboutPage(model: model)
                }
            }
            .formStyle(.grouped)
        }
    }
}

/// Ô màu có biểu tượng trắng như Cài đặt hệ thống.
private struct SymbolTile: View {
    let symbol: String
    let color: Color
    let size: CGFloat

    var body: some View {
        Image(systemName: symbol)
            .font(.system(size: size * 0.54, weight: .medium))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(color.gradient, in: RoundedRectangle(cornerRadius: size * 0.25, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: size * 0.25, style: .continuous)
                    .strokeBorder(.white.opacity(0.24), lineWidth: 0.5)
            )
            .shadow(color: color.opacity(0.22), radius: 2, y: 1)
            .accessibilityHidden(true)
    }
}

/// Công tắc có dòng giải thích bên dưới.
private struct Switch: View {
    let title: String
    let note: String
    @Binding var isOn: Bool

    init(_ title: String, _ note: String, _ isOn: Binding<Bool>) {
        self.title = title
        self.note = note
        _isOn = isOn
    }

    var body: some View {
        Toggle(isOn: $isOn) {
            Text(title)
            Text(note)
        }
    }
}

private struct TypingPage: View {
    @ObservedObject var model: SettingsModel

    var body: some View {
        Form {
            if !model.isTrusted { permissionSection }
            Section {
                Toggle(isOn: $model.state.enabled) {
                    HStack(spacing: 12) {
                        SymbolTile(symbol: "keyboard.fill", color: .blue, size: 38)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(model.L("Gõ tiếng Việt", "Vietnamese Typing")).font(.headline)
                            Text(model.L("Nhớ riêng cho từng ứng dụng", "Remembered for each app"))
                                .font(.subheadline).foregroundStyle(.secondary)
                        }
                    }
                    .padding(.vertical, 3)
                }
                Picker(selection: $model.state.method) {
                    Text("Telex").tag(UInt8(0))
                    Text("VNI").tag(UInt8(1))
                    Text("VIQR").tag(UInt8(2))
                } label: {
                    Text(model.L("Kiểu gõ", "Input Method"))
                    Text(model.L("Telex: aa → â, s → sắc · VNI: a6 → â, 1 → sắc", "Telex: aa → â, s → acute · VNI: a6 → â, 1 → acute"))
                }
                .pickerStyle(.segmented)
                Picker(selection: $model.state.toggleHotkey) {
                    Text("Control + Shift").tag("ctrl+shift")
                    Text("Option + Z").tag("opt+z")
                    Text("Control + Option + E").tag("ctrl+opt+e")
                    Text("Control + Shift + E").tag("ctrl+shift+e")
                    Text("Command + Shift + E").tag("cmd+shift+e")
                } label: {
                    Text(model.L("Phím chuyển Việt – Anh", "Switch Vietnamese / English"))
                    Text(model.L("Hoặc bấm chữ V / E trên thanh menu", "Or click V / E in the menu bar"))
                }
                Switch(
                    model.L("Âm báo khi chuyển", "Sound When Switching"),
                    model.L("Lỡ chạm phím chuyển là biết ngay", "Notice accidental switches right away"),
                    $model.state.toggleSound
                )
            }
            Section(model.L("Đặt dấu và chính tả", "Tones and Spelling")) {
                Switch(
                    model.L("Đặt dấu kiểu mới (hoà, thuý)", "Modern Tone Marks (hoà, thuý)"),
                    model.L("Tắt thì gõ ra hòa, thúy", "Turn off for hòa, thúy"), $model.state.modernTone
                )
                Switch(
                    model.L("Giữ nguyên từ tiếng Anh", "Keep English Words"),
                    model.L("Không đặt dấu vào từ tiếng Anh và địa chỉ web", "No tone marks on English words and web addresses"),
                    $model.state.smartRestore
                )
                Switch(
                    model.L("Tự sửa lỗi gõ nhầm", "Fix Typos"),
                    model.L("Sửa khi gõ đảo phím, thiếu mũ, nhầm g và gh", "Fixes swapped keys, missing marks and g / gh mix-ups"),
                    $model.state.autoCorrect
                )
            }
            Section(model.L("Nâng cao", "Advanced")) {
                Switch(
                    model.L("Viết hoa đầu câu", "Capitalize Sentences"),
                    model.L("Sau . ! ? và dấu cách, hoặc sau Enter", "After . ! ? plus space, or after Enter"),
                    $model.state.autoCapitalize
                )
                Switch(
                    model.L("Gõ nhanh phụ âm", "Quick Consonants"),
                    model.L("cc → ch, nn → ng, f → ph, j → gi; cuối từ g → ng, h → nh", "cc → ch, nn → ng, f → ph, j → gi; final g → ng, h → nh"),
                    $model.state.quickTyping
                )
                Switch(
                    model.L("Gõ W đứng riêng ra chữ ư", "Standalone W → ư"),
                    model.L("Tắt thì chỉ uw mới ra ư", "Turn off to require uw"), $model.state.wStandaloneUHorn
                )
                Switch(
                    model.L("Tự tắt bộ gõ khác", "Quit Other Vietnamese Keyboards"),
                    model.L("Hai bộ gõ chạy cùng lúc sẽ lặp chữ, sai dấu", "Two at once cause doubled letters and wrong tones"),
                    $model.state.quitRivals
                )
                Picker(selection: $model.state.remoteMode) {
                    Text(model.L("Để máy kia gõ", "Let the remote PC type")).tag(UInt8(0))
                    Text(model.L("Gõ từ máy này", "Type from this Mac")).tag(UInt8(1))
                } label: {
                    Text(model.L("Khi điều khiển máy khác", "When Controlling Another PC"))
                    Text(model.L("Chọn gõ từ máy này nếu máy kia chưa có bộ gõ", "Type from this Mac if the other PC has no Vietnamese keyboard"))
                }
            }
        }
    }

    private var permissionSection: some View {
        Section {
            LabeledContent {
                Button(model.L("Mở Cài đặt…", "Open Settings…")) { openAccessibility() }
            } label: {
                Label(model.L("Cần quyền Trợ năng để gõ được", "Accessibility access is needed to type"),
                      systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.orange)
            }
        }
    }
}

private func openAccessibility() {
    if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
        NSWorkspace.shared.open(url)
    }
}

/// Nút xóa ở cuối hàng.
private struct RemoveButton: View {
    let label: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "minus.circle.fill").foregroundStyle(.secondary)
        }
        .buttonStyle(.borderless)
        .help(label)
        .accessibilityLabel(label)
    }
}

private struct ShortcutsPage: View {
    @ObservedObject var model: SettingsModel
    @State private var key = ""
    @State private var text = ""
    @FocusState private var isKeyFocused: Bool

    var body: some View {
        Form {
            Section {
                Switch(
                    model.L("Bật gõ tắt", "Text Shortcuts"),
                    model.L("Gõ từ tắt rồi bấm phím cách", "Type a shortcut, then press Space"), $model.state.macroEnabled
                )
                Switch(
                    model.L("Dùng cả khi gõ tiếng Anh", "Also in English Mode"),
                    model.L("Chỉ thay từ tắt, không đặt dấu", "Expands shortcuts without adding tones"), $model.state.macroInEnglish
                )
                .disabled(!model.state.macroEnabled)
            }
            Section(model.L("Thêm từ mới", "New Shortcut")) {
                TextField(model.L("Từ tắt", "Shortcut"), text: $key, prompt: Text("vn"))
                    .focused($isKeyFocused)
                TextField(model.L("Nội dung", "Replacement"), text: $text, prompt: Text("Việt Nam"))
                    .onSubmit(add)
                HStack {
                    Spacer()
                    Button(model.L("Thêm", "Add"), action: add)
                        .buttonStyle(.borderedProminent)
                        .disabled(cleanKey.isEmpty || cleanText.isEmpty)
                }
            }
            Section {
                if model.state.macros.isEmpty {
                    Text(model.L("Chưa có từ gõ tắt nào", "No shortcuts yet")).foregroundStyle(.secondary)
                }
                ForEach(model.state.macros.keys.sorted(), id: \.self) { key in
                    LabeledContent {
                        HStack(spacing: 10) {
                            Text(model.state.macros[key] ?? "").foregroundStyle(.secondary).lineLimit(2)
                            RemoveButton(label: model.L("Xóa", "Remove")) { model.state.macros.removeValue(forKey: key) }
                        }
                    } label: {
                        Text(key).font(.body.weight(.semibold))
                    }
                }
            } header: {
                HStack {
                    Text(model.L("Từ gõ tắt", "Saved Shortcuts"))
                    Spacer()
                    Button(model.L("Nhập…", "Import…")) { model.importMacros() }
                    Button(model.L("Xuất…", "Export…")) { model.exportMacros() }.disabled(model.state.macros.isEmpty)
                }
                .controlSize(.small)
            }
        }
    }

    private var cleanKey: String { key.trimmingCharacters(in: .whitespaces) }
    private var cleanText: String { text.trimmingCharacters(in: .whitespaces) }

    private func add() {
        guard !cleanKey.isEmpty, !cleanText.isEmpty else { return }
        model.state.macros[cleanKey] = cleanText
        key = ""
        text = ""
        isKeyFocused = true
    }
}

private struct AppsPage: View {
    @ObservedObject var model: SettingsModel

    var body: some View {
        Form {
            Section {
                if model.state.bypassApps.isEmpty {
                    Text(model.L("Chưa chọn ứng dụng nào", "No apps yet")).foregroundStyle(.secondary)
                }
                ForEach(model.state.bypassApps, id: \.self) { id in
                    LabeledContent {
                        RemoveButton(label: model.L("Xóa", "Remove")) { model.state.bypassApps.removeAll { $0 == id } }
                    } label: {
                        AppLabel(id: id)
                    }
                }
                HStack {
                    Spacer()
                    Menu(model.L("Thêm ứng dụng", "Add App")) {
                        ForEach(candidates, id: \.self) { id in
                            Button { model.state.bypassApps.append(id) } label: { AppLabel(id: id) }
                        }
                    }
                    .fixedSize()
                }
            } header: {
                Text(model.L("Luôn gõ tiếng Anh trong", "Always Type English In"))
            } footer: {
                Text(model.L("Ô mật khẩu luôn được tự bỏ qua.", "Password fields are always skipped."))
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    /// App đang mở mà chưa có trong danh sách.
    private var candidates: [String] {
        let open = NSWorkspace.shared.runningApplications.filter { $0.activationPolicy == .regular }
        let ids = Set(open.compactMap(\.bundleIdentifier)).subtracting(model.state.bypassApps)
        return ids.sorted { AppLabel.name($0).localizedCaseInsensitiveCompare(AppLabel.name($1)) == .orderedAscending }
    }
}

/// Tên và biểu tượng thật của app. App đã gỡ thì không còn tên, đành hiện mã.
private struct AppLabel: View {
    let id: String

    static func path(_ id: String) -> String? { NSWorkspace.shared.urlForApplication(withBundleIdentifier: id)?.path }
    static func name(_ id: String) -> String { path(id).map(FileManager.default.displayName(atPath:)) ?? id }

    var body: some View {
        Label {
            Text(Self.name(id))
        } icon: {
            Image(nsImage: icon)
        }
    }

    private var icon: NSImage {
        let image = Self.path(id).map(NSWorkspace.shared.icon(forFile:)) ?? NSWorkspace.shared.icon(for: .applicationBundle)
        image.size = NSSize(width: 20, height: 20)
        return image
    }
}

private struct SystemPage: View {
    @ObservedObject var model: SettingsModel

    var body: some View {
        Form {
            Section {
                Picker(model.L("Giao diện", "Appearance"), selection: $model.state.appearanceMode) {
                    Text(model.L("Tự động", "Auto")).tag(UInt8(0))
                    Text(model.L("Sáng", "Light")).tag(UInt8(1))
                    Text(model.L("Tối", "Dark")).tag(UInt8(2))
                }
                .pickerStyle(.segmented)
                Picker(model.L("Ngôn ngữ", "Language"), selection: $model.state.uiLanguage) {
                    Text(model.L("Theo hệ thống", "System")).tag("auto")
                    Text("Tiếng Việt").tag("vi")
                    Text("English").tag("en")
                }
                Picker(model.L("Biểu tượng thanh menu", "Menu Bar Icon"), selection: $model.state.badgeStyle) {
                    Text(model.L("Chữ V / E", "Letter V / E")).tag(UInt8(0))
                    Text(model.L("Ô màu", "Colored Badge")).tag(UInt8(1))
                }
            }
            Section {
                Toggle(model.L("Mở cùng macOS", "Open at Login"), isOn: $model.state.launchAtLogin)
                LabeledContent(model.L("Quyền Trợ năng", "Accessibility Access")) {
                    if model.isTrusted {
                        Label(model.L("Đã cấp", "Granted"), systemImage: "checkmark.circle.fill").foregroundStyle(.green)
                    } else {
                        Button(model.L("Mở Cài đặt…", "Open Settings…")) { openAccessibility() }
                    }
                }
                LabeledContent {
                    Button(model.L("Kiểm tra", "Check Now")) { model.onCheckUpdates() }.disabled(model.isUpdating)
                } label: {
                    Text(model.L("Cập nhật", "Updates"))
                    if model.updateText.isEmpty {
                        Text(model.L("Tự cài khi máy rảnh, luôn kiểm chữ ký", "Installs when idle, always signature-checked"))
                    } else {
                        Text(model.updateText).foregroundStyle(model.updateColor)
                    }
                }
            }
            Section {
                LabeledContent(model.L("Unicode sang", "Unicode to")) {
                    Button("TCVN3") { model.convert(0, "TCVN3") }
                    Button("VNI") { model.convert(2, "VNI") }
                }
                LabeledContent(model.L("TCVN3 sang", "TCVN3 to")) {
                    Button("Unicode") { model.convert(1, "Unicode") }
                }
            } header: {
                Text(model.L("Chuyển bảng mã đoạn vừa chép", "Convert Copied Text"))
            } footer: {
                if !model.notice.isEmpty {
                    Text(model.notice).frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
    }
}

private struct AboutPage: View {
    @ObservedObject var model: SettingsModel

    var body: some View {
        Form {
            Section {
                LabeledContent(model.L("Phiên bản", "Version"), value: version)
                LabeledContent {
                    Button(model.L("Kiểm tra ngay", "Check Now")) { model.onCheckUpdates() }
                        .disabled(model.isUpdating)
                } label: {
                    Text(model.L("Cập nhật phần mềm", "Software Update"))
                    if model.updateText.isEmpty {
                        Text(model.L("Tự kiểm tra và cài ngầm khi có bản mới", "Checks and installs updates silently in the background"))
                    } else {
                        Text(model.updateText).foregroundStyle(model.updateColor)
                    }
                }
                LabeledContent {
                    Button(model.L("Lưu đoạn vừa gõ", "Save Last Typing")) { model.onSaveTypingReport() }
                } label: {
                    Text(model.L("Gặp lỗi gõ?", "Typing Glitch?"))
                    Text(model.L("Bấm Control + Option + L ngay lúc đó cũng được", "Or press Control + Option + L right away"))
                }
            } header: {
                VStack(spacing: 8) {
                    Image(nsImage: NSApp.applicationIconImage)
                        .resizable()
                        .frame(width: 96, height: 96)
                        .shadow(color: .black.opacity(0.14), radius: 10, y: 4)
                    Text("EnVi").font(.title.bold())
                    Text("v\(version)")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 3)
                        .background(.quaternary, in: Capsule())
                    Label(
                        model.L("Mọi phím gõ chỉ xử lý trên máy này, không gửi đi đâu.", "Keystrokes stay on this Mac and are never sent anywhere."),
                        systemImage: "lock.shield.fill"
                    )
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity)
                .padding(.bottom, 12)
            }
        }
    }

    private var version: String {
        Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "?"
    }
}
