// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import Cocoa

/// Ô nhập giả giống trình duyệt / Spotlight: gõ xong tự điền phần còn lại và bôi đen nó.
final class SuggestingBox: NSTextView {
    var suggestion = ""

    override func insertText(_ string: Any, replacementRange: NSRange) {
        super.insertText(string, replacementRange: replacementRange)
        let caret = selectedRange().location
        guard !suggestion.isEmpty, caret == (self.string as NSString).length else { return }
        textStorage?.append(NSAttributedString(string: suggestion))
        setSelectedRange(NSRange(location: caret, length: (suggestion as NSString).length))
    }
}

let nowhere = NSRange(location: NSNotFound, length: 0)

func screen(before: String, after: String = "", suggestion: String = "", erase: Int, type: String, clearing: Bool) -> String {
    let box = SuggestingBox(frame: NSRect(x: 0, y: 0, width: 300, height: 30))
    box.insertText(after, replacementRange: nowhere)
    box.setSelectedRange(NSRange(location: 0, length: 0))
    box.suggestion = suggestion
    box.insertText(before, replacementRange: nowhere)
    box.suggestion = ""
    for step in SuggestionPolicy.erase(erase, clearingSuggestion: clearing) {
        switch step {
        case .text(let text): box.insertText(text, replacementRange: nowhere)
        case .backspace: box.deleteBackward(nil)
        }
    }
    box.insertText(type, replacementRange: nowhere)
    return box.string
}

var failures = 0
func check<T: Equatable>(_ name: String, _ got: T, _ want: T) {
    if got != want {
        failures += 1
        print("FAIL \(name): got \(got), want \(want)")
    }
}

@main
enum Runner {
    static func main() {
        _ = NSApplication.shared
        // Ca đối chứng: ô giả phải tái hiện đúng lỗi khi không xử lý gợi ý.
        check("tai hien loi", screen(before: "d", suggestion: "uckduckgo", erase: 1, type: "đ", clearing: false), "dđ")
        check("co goi y", screen(before: "d", suggestion: "uckduckgo", erase: 1, type: "đ", clearing: true), "đ")
        check("co goi y, xoa 2", screen(before: "viet", suggestion: " nam", erase: 2, type: "ệt", clearing: true), "việt")
        check("khong goi y", screen(before: "viet", erase: 2, type: "ệt", clearing: true), "việt")
        check("giua chu", screen(before: "tim d", after: "abc", erase: 1, type: "đ", clearing: true), "tim đabc")
        check("khong xoa", SuggestionPolicy.erase(0, clearingSuggestion: true), [])
        check("o thuong", SuggestionPolicy.erase(2, clearingSuggestion: false), [.backspace, .backspace])

        // 26/12: gõ thật vào ô tự điền trong trang ra "dđã", "nguười".
        check("o nhap trong trang", SuggestionPolicy.isWebInput(roles: ["AXTextField", "AXGroup", "AXWebArea"]), true)
        check("o tim kiem trong trang", SuggestionPolicy.isWebInput(roles: ["AXComboBox", "AXGroup", "AXWebArea"]), true)
        // Google Docs, Notion là vùng soạn thảo: chèn khoảng trắng phụ vào đó làm hỏng chữ.
        check("vung soan thao", SuggestionPolicy.isWebInput(roles: ["AXTextArea", "AXGroup", "AXWebArea"]), false)
        check("thanh dia chi khong phai o trong trang", SuggestionPolicy.isWebInput(roles: ["AXTextField", "AXToolbar", "AXWindow"]), false)
        check("trong trang co boi den", SuggestionPolicy.needsClearing(.webInput, hasSelection: true), true)
        check("trong trang khong boi den", SuggestionPolicy.needsClearing(.webInput, hasSelection: false), false)
        check("dia chi luon don", SuggestionPolicy.needsClearing(.addressBar, hasSelection: false), true)
        check("o thuong khong don", SuggestionPolicy.needsClearing(.none, hasSelection: true), false)

        check("thanh dia chi", SuggestionPolicy.isAddressBar(roles: ["AXTextField", "AXGroup", "AXToolbar", "AXWindow"]), true)
        check("o trong trang", SuggestionPolicy.isAddressBar(roles: ["AXTextField", "AXGroup", "AXWebArea"]), false)
        check("qua sau", SuggestionPolicy.isAddressBar(roles: ["AXTextField", "AXGroup", "AXGroup"]), false)
        check("khong phai o nhap", SuggestionPolicy.isAddressBar(roles: ["AXButton", "AXWindow"]), false)
        check("khong ro", SuggestionPolicy.isAddressBar(roles: []), false)
        check("spotlight macOS 27", SuggestionPolicy.isLauncher("com.apple.campo"), true)
        check("spotlight cu", SuggestionPolicy.isLauncher("com.apple.Spotlight"), true)
        check("app thuong", SuggestionPolicy.isLauncher("com.apple.Notes"), false)
        check("launcher hop le", SuggestionPolicy.isLauncherWindow(layer: 23, alpha: 1.0, width: 680, height: 60, bundleId: "com.apple.Spotlight"), true)
        check("launcher trong suot bo qua", SuggestionPolicy.isLauncherWindow(layer: 23, alpha: 0.0, width: 680, height: 60, bundleId: "com.apple.Spotlight"), false)
        check("lop phu toan man hinh phu bo qua", SuggestionPolicy.isLauncherWindow(layer: 23, alpha: 1.0, width: 2560, height: 1440, bundleId: "com.apple.Spotlight"), false)
        print(failures == 0 ? "SUGGESTION_OK" : "SUGGESTION_FAILED \(failures)")
        exit(failures == 0 ? 0 : 1)
    }
}
