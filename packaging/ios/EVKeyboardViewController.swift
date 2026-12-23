#if canImport(UIKit)
import UIKit

/// iOS App Store Custom Keyboard Extension host skeleton for `EV`.
///
/// App Store compliance:
/// - Does NOT require `RequestsOpenAccess` (zero network, zero clipboard).
/// - Uses `adapter-mobile` with hard 256 KiB dictionary ceiling (safe under iOS Jetsam ~30-50 MB limit).
/// - Password fields (`textDocumentProxy.isSecureTextEntry == true`) automatically pass through.
final class EVKeyboardViewController: UIInputViewController {
    override func textWillChange(_ textInput: UITextInput?) {
        super.textWillChange(textInput)
        // Notify `adapter-mobile` focus epoch reset when active field changes.
    }

    override func textDidChange(_ textInput: UITextInput?) {
        super.textDidChange(textInput)
        let isSecure = textDocumentProxy.isSecureTextEntry ?? false
        _ = isSecure
    }
}
#endif
