import Cocoa
import InputMethodKit

/// Native macOS `IMKInputController` host bridging keystrokes to `adapter-mac` (`libadapter_mac.a`).
///
/// Safety & Privacy:
/// - Zero network calls, zero keystroke logging.
/// - Every `text_utf8` returned from Rust is freed deterministically via `vietime_mac_free_string`.
/// - `focus_epoch` is bumped on every `activateServer` / `deactivateServer` / `commitComposition`.
@objc(VietImeInputController)
final class VietImeInputController: IMKInputController {
    private var handle: OpaquePointer?
    private var currentMethod: UInt8 = 0 // 0 = Telex, 1 = VNI
    private var modernTone: UInt8 = 1    // 1 = Modern (hoà), 0 = Classic (hòa)

    override init!(server: IMKServer!, delegate: Any!, client inputClient: Any!) {
        super.init(server: server, delegate: delegate, client: inputClient)
        self.handle = vietime_mac_new(currentMethod, modernTone)
        syncFocus(client: inputClient)
    }

    deinit {
        if let h = handle {
            vietime_mac_free(h)
            handle = nil
        }
    }

    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        syncFocus(client: sender)
    }

    override func deactivateServer(_ sender: Any!) {
        commitComposition(sender)
        syncFocus(client: sender)
        super.deactivateServer(sender)
    }

    override func commitComposition(_ sender: Any!) {
        guard let client = sender as? IMKTextInput else { return }
        let marked = client.markedRange()
        if marked.location != NSNotFound && marked.length > 0 {
            client.setMarkedText(
                "",
                selectionRange: NSRange(location: 0, length: 0),
                replacementRange: NSRange(location: NSNotFound, length: NSNotFound)
            )
        }
        syncFocus(client: sender)
    }

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event = event, event.type == .keyDown else {
            return false
        }
        guard let h = handle, let client = sender as? IMKTextInput else {
            return false
        }

        let unicodeScalar: UInt32 = event.characters?.unicodeScalars.first?.value ?? 0
        let timestampMs = UInt64(max(0, event.timestamp * 1000.0))

        let result = vietime_mac_handle_key(
            h,
            event.keyCode,
            UInt64(event.modifierFlags.rawValue),
            unicodeScalar,
            timestampMs,
            0,
            0
        )
        defer {
            if result.text_utf8 != nil {
                vietime_mac_free_string(result.text_utf8)
            }
        }

        let notFoundRange = NSRange(location: NSNotFound, length: NSNotFound)

        switch result.kind {
        case VIETIME_MAC_PASS_THROUGH:
            return false

        case VIETIME_MAC_HANDLED_NO_OP:
            return true

        case VIETIME_MAC_SET_MARKED_TEXT:
            let text = result.text_utf8.map { String(cString: $0) } ?? ""
            let attr = NSAttributedString(
                string: text,
                attributes: [.underlineStyle: NSUnderlineStyle.single.rawValue]
            )
            client.setMarkedText(
                attr,
                selectionRange: NSRange(location: result.cursor_chars, length: 0),
                replacementRange: notFoundRange
            )
            return true

        case VIETIME_MAC_INSERT_TEXT:
            let text = result.text_utf8.map { String(cString: $0) } ?? ""
            client.insertText(text, replacementRange: notFoundRange)
            return true

        case VIETIME_MAC_UNMARK_TEXT:
            client.setMarkedText(
                "",
                selectionRange: NSRange(location: 0, length: 0),
                replacementRange: notFoundRange
            )
            return true

        case VIETIME_MAC_YIELD_TO_APP:
            client.setMarkedText(
                "",
                selectionRange: NSRange(location: 0, length: 0),
                replacementRange: notFoundRange
            )
            return false

        default:
            return false
        }
    }

    override func menu() -> NSMenu! {
        let menu = NSMenu(title: "EV")

        let telexItem = NSMenuItem(
            title: "Kiểu gõ: Telex",
            action: #selector(selectTelex(_:)),
            keyEquivalent: ""
        )
        telexItem.target = self
        telexItem.state = currentMethod == 0 ? .on : .off
        menu.addItem(telexItem)

        let vniItem = NSMenuItem(
            title: "Kiểu gõ: VNI",
            action: #selector(selectVni(_:)),
            keyEquivalent: ""
        )
        vniItem.target = self
        vniItem.state = currentMethod == 1 ? .on : .off
        menu.addItem(vniItem)

        menu.addItem(NSMenuItem.separator())

        let toneItem = NSMenuItem(
            title: "Đặt dấu kiểu mới (hoà, khoẻ, thuý)",
            action: #selector(toggleTonePlacement(_:)),
            keyEquivalent: ""
        )
        toneItem.target = self
        toneItem.state = modernTone != 0 ? .on : .off
        menu.addItem(toneItem)

        return menu
    }

    @objc private func selectTelex(_ sender: Any?) {
        currentMethod = 0
        if let h = handle {
            vietime_mac_set_config(h, currentMethod, modernTone)
        }
    }

    @objc private func selectVni(_ sender: Any?) {
        currentMethod = 1
        if let h = handle {
            vietime_mac_set_config(h, currentMethod, modernTone)
        }
    }

    @objc private func toggleTonePlacement(_ sender: Any?) {
        modernTone = modernTone == 0 ? 1 : 0
        if let h = handle {
            vietime_mac_set_config(h, currentMethod, modernTone)
        }
    }

    private func syncFocus(client: Any?) {
        guard let h = handle else { return }
        let bundleId = (client as? IMKTextInput)?.bundleIdentifier() ?? ""
        let className = client.map { String(describing: type(of: $0)) } ?? "IMKTextInput"
        bundleId.withCString { bPtr in
            className.withCString { cPtr in
                _ = vietime_mac_focus_changed(h, bPtr, cPtr)
            }
        }
    }
}
