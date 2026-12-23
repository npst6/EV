#if canImport(UIKit)
import UIKit

/// Production iOS App Store Custom Keyboard Extension host wired to `libadapter_mobile.a` (`vietime_mobile.h`).
///
/// App Store & Privacy guarantees:
/// - `RequestsOpenAccess = false` (100% offline, zero network, zero clipboard access).
/// - Enforces hard 256 KiB dictionary ceiling inside `adapter-mobile` (immune to iOS Jetsam OOM kills).
/// - Automatically switches to `PassThrough` when `textDocumentProxy.isSecureTextEntry == true`.
final class EVKeyboardViewController: UIInputViewController {
    private var handle: OpaquePointer?

    override func viewDidLoad() {
        super.viewDidLoad()
        // platform: 1 = iOS Extension, method: 0 = Telex, modern_tone: 1 = Modern (hoà)
        self.handle = vietime_mobile_new(1, 0, 1)
    }

    deinit {
        if let h = handle {
            vietime_mobile_free(h)
            handle = nil
        }
    }

    override func textWillChange(_ textInput: UITextInput?) {
        super.textWillChange(textInput)
        syncFieldState()
    }

    override func textDidChange(_ textInput: UITextInput?) {
        super.textDidChange(textInput)
        syncFieldState()
    }

    /// Call from keyboard key buttons:
    /// `keyKind`: 0 = Char, 1 = Backspace, 2 = Space, 3 = Return, 4 = RevertRaw.
    func handleKeyTap(keyKind: UInt8, character: Character? = nil) {
        guard let h = handle else { return }
        let scalar: UInt32 = character?.unicodeScalars.first?.value ?? 0
        let ts = UInt64(Date().timeIntervalSince1970 * 1000.0)
        let res = vietime_mobile_on_tap(h, keyKind, scalar, ts)
        defer {
            if res.text_utf8 != nil {
                vietime_mobile_free_string(res.text_utf8)
            }
        }

        switch res.kind {
        case VIETIME_MOBILE_PASS_THROUGH:
            if keyKind == 1 {
                textDocumentProxy.deleteBackward()
            } else if keyKind == 2 {
                textDocumentProxy.insertText(" ")
            } else if keyKind == 3 {
                textDocumentProxy.insertText("\n")
            } else if let ch = character {
                textDocumentProxy.insertText(String(ch))
            }

        case VIETIME_MOBILE_IOS_PROXY_DELTA:
            for _ in 0..<res.delete_backward_count {
                textDocumentProxy.deleteBackward()
            }
            if let ptr = res.text_utf8 {
                textDocumentProxy.insertText(String(cString: ptr))
            }

        case VIETIME_MOBILE_COMMIT_TEXT, VIETIME_MOBILE_SET_COMPOSING_TEXT:
            if let ptr = res.text_utf8 {
                textDocumentProxy.insertText(String(cString: ptr))
            }

        case VIETIME_MOBILE_NO_OP, VIETIME_MOBILE_FINISH_COMPOSING:
            break

        default:
            break
        }
    }

    private func syncFieldState() {
        guard let h = handle else { return }
        let isSecure: UInt8 = (textDocumentProxy.isSecureTextEntry ?? false) ? 1 : 0
        _ = vietime_mobile_field_changed(h, isSecure)
    }
}
#endif
