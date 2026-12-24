// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#if canImport(UIKit)
import UIKit

/// Production iOS App Store Custom Keyboard Extension host wired to `libadapter_mobile.a` (`vietime_mobile.h`).
///
/// Includes a lightweight native UIKit QWERTY layout (0 external deps, `RequestsOpenAccess = false`,
/// hard 256 KiB dictionary ceiling, automatic `PassThrough` on `isSecureTextEntry`).
final class EVKeyboardViewController: UIInputViewController {
    private var handle: OpaquePointer?
    private var shifted = false
    private var symbolMode = false
    private var vietnameseEnabled = true
    private var letterButtons: [UIButton] = []
    private let impactFeedback = UIImpactFeedbackGenerator(style: .light)
    private let alphaRows = [
        ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
        ["a", "s", "d", "f", "g", "h", "j", "k", "l"],
        ["⇧", "z", "x", "c", "v", "b", "n", "m", "⌫"],
        ["123", "🌐", "V", "EV · Tiếng Việt", ".", "⏎"],
    ]
    private let symbolRows = [
        ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
        ["-", "/", ":", ";", "(", ")", "@", "&", "\"", "?"],
        ["ABC", ".", ",", "!", "'", "+", "=", "_", "⌫"],
        ["ABC", "🌐", "V", "EV · Tiếng Việt", ".", "⏎"],
    ]

    override func viewDidLoad() {
        super.viewDidLoad()
        self.handle = vietime_mobile_new(1, 0, 1) // iOS Extension, Telex, Modern
        buildQwertyLayout()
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

    private func buildQwertyLayout() {
        view.subviews.forEach { $0.removeFromSuperview() }
        letterButtons.removeAll()
        view.backgroundColor = .systemGroupedBackground
        let rootStack = UIStackView()
        rootStack.axis = .vertical
        rootStack.spacing = 8
        rootStack.distribution = .fillEqually
        rootStack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(rootStack)

        NSLayoutConstraint.activate([
            rootStack.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 4),
            rootStack.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -4),
            rootStack.topAnchor.constraint(equalTo: view.topAnchor, constant: 6),
            rootStack.bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: -6),
            rootStack.heightAnchor.constraint(equalToConstant: 216),
        ])

        let activeRows = symbolMode ? symbolRows : alphaRows
        for row in activeRows {
            let rowStack = UIStackView()
            rowStack.axis = .horizontal
            rowStack.spacing = 5
            rowStack.distribution = .fillProportionally
            for rawTitle in row {
                let title = (rawTitle == "V") ? (vietnameseEnabled ? "V" : "E") : rawTitle
                let btn = UIButton(type: .system)
                btn.setTitle(title, for: .normal)
                btn.titleLabel?.font = UIFont.systemFont(ofSize: 17, weight: .medium)
                btn.backgroundColor = .secondarySystemBackground
                btn.setTitleColor(.label, for: .normal)
                btn.layer.cornerRadius = 6
                btn.layer.shadowColor = UIColor.black.cgColor
                btn.layer.shadowOpacity = 0.14
                btn.layer.shadowOffset = CGSize(width: 0, height: 1)
                btn.layer.shadowRadius = 0.5
                btn.addTarget(self, action: #selector(keyButtonTapped(_:)), for: .touchUpInside)
                if title.count == 1, title.first?.isLetter == true {
                    letterButtons.append(btn)
                }
                rowStack.addArrangedSubview(btn)
            }
            rootStack.addArrangedSubview(rowStack)
        }
    }

    private func syncLetterCaps() {
        for btn in letterButtons {
            if let cur = btn.currentTitle {
                btn.setTitle(shifted ? cur.uppercased() : cur.lowercased(), for: .normal)
            }
        }
    }

    @objc private func keyButtonTapped(_ sender: UIButton) {
        guard let label = sender.currentTitle else { return }
        impactFeedback.impactOccurred()
        switch label {
        case "⇧":
            shifted.toggle()
            syncLetterCaps()
        case "123":
            symbolMode = true
            buildQwertyLayout()
        case "ABC":
            symbolMode = false
            buildQwertyLayout()
        case "V", "E":
            vietnameseEnabled.toggle()
            if let h = handle {
                _ = vietime_mobile_field_changed(h, vietnameseEnabled ? 0 : 1)
            }
            buildQwertyLayout()
        case "⌫":
            handleKeyTap(keyKind: 1)
        case "🌐":
            advanceToNextInputMode()
        case "EV · Tiếng Việt":
            handleKeyTap(keyKind: 2)
        case "⏎":
            handleKeyTap(keyKind: 3)
        default:
            let ch = shifted ? label.uppercased() : label.lowercased()
            if shifted {
                shifted = false
                syncLetterCaps()
            }
            if let first = ch.first {
                handleKeyTap(keyKind: 0, character: first)
            }
        }
    }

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
