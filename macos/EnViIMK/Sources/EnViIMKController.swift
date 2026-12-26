// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Chế độ bộ gõ InputMethodKit (IMK) tùy chọn thứ hai trên macOS: dùng preedit gốc (`setMarkedText`),
// vẫn gõ được tiếng Việt ngay cả khi ứng dụng khác giữ khóa Secure Event Input.

import Cocoa
import InputMethodKit

@objc(EnViIMKController)
final class EnViIMKController: IMKInputController {
    private var handle: OpaquePointer?

    override init!(server: IMKServer!, delegate: Any!, client inputClient: Any!) {
        super.init(server: server, delegate: delegate, client: inputClient)
        if let h = envi_mac_new(0, 1) {
            // Chế độ IMK dùng preedit gốc, không xóa/gõ lại bằng Backspace.
            envi_mac_set_legacy_mode(h, 0)
            envi_mac_set_smart_restore(h, 1)
            self.handle = h
        }
    }

    deinit {
        if let h = handle {
            envi_mac_free(h)
        }
    }

    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        guard let h = handle, let client = sender as? IMKTextInput else { return }
        let bundleId = client.bundleIdentifier() ?? ""
        bundleId.withCString { bid in
            "IMKTextInput".withCString { cls in
                _ = envi_mac_focus_changed(h, bid, cls)
            }
        }
    }

    override func deactivateServer(_ sender: Any!) {
        commitComposition(sender)
        super.deactivateServer(sender)
    }

    override func commitComposition(_ sender: Any!) {
        guard let client = sender as? IMKTextInput else { return }
        client.setMarkedText(
            "",
            selectionRange: NSRange(location: 0, length: 0),
            replacementRange: NSRange(location: NSNotFound, length: NSNotFound)
        )
    }

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event = event, event.type == .keyDown,
              let h = handle,
              let client = sender as? IMKTextInput else {
            return false
        }
        let scalar: UInt32 = event.characters?.unicodeScalars.first?.value ?? 0
        let tsMs = UInt64(event.timestamp * 1000.0)
        let res = envi_mac_handle_key(
            h,
            event.keyCode,
            UInt64(event.modifierFlags.rawValue),
            scalar,
            tsMs,
            0,
            0
        )
        defer {
            if let ptr = res.text_utf8 {
                envi_mac_free_string(ptr)
            }
        }

        let text = res.text_utf8.map { String(cString: $0) } ?? ""
        let notFound = NSRange(location: NSNotFound, length: NSNotFound)
        switch res.kind {
        case ENVI_MAC_PASS_THROUGH, ENVI_MAC_YIELD_TO_APP:
            return false
        case ENVI_MAC_HANDLED_NO_OP:
            return true
        case ENVI_MAC_SET_MARKED_TEXT:
            let attrs: [NSAttributedString.Key: Any] = [
                .underlineStyle: NSUnderlineStyle.single.rawValue,
            ]
            let marked = NSAttributedString(string: text, attributes: attrs)
            let len = (text as NSString).length
            client.setMarkedText(marked, selectionRange: NSRange(location: len, length: 0), replacementRange: notFound)
            return true
        case ENVI_MAC_INSERT_TEXT:
            client.insertText(text, replacementRange: notFound)
            return true
        case ENVI_MAC_UNMARK_TEXT:
            client.setMarkedText("", selectionRange: NSRange(location: 0, length: 0), replacementRange: notFound)
            return false
        default:
            return false
        }
    }
}
