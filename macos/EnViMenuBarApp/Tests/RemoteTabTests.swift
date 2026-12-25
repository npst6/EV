// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import Cocoa

final class Node: PageNode {
    let values: [String: String]
    let kids: [Node]
    let busy: Bool
    weak var up: Node?
    init(_ values: [String: String], _ kids: [Node] = [], busy: Bool = false) {
        self.values = values
        self.kids = kids
        self.busy = busy
        for kid in kids { kid.up = self }
    }
    func text(_ attribute: String) -> String?? { busy ? nil : .some(values[attribute]) }
    func children() -> [Node]? { busy ? nil : kids }
    func parent() -> Node? { up }
}

var failures = 0
func check(_ name: String, _ got: RemoteTab.Kind, _ want: RemoteTab.Kind) {
    if got != want {
        failures += 1
        print("FAIL \(name): got \(got), want \(want)")
    }
}

func page(_ url: String?, busy: Bool = false) -> Node {
    var values = ["AXRole": "AXWebArea"]
    values["AXURL"] = url
    return Node(values, busy: busy)
}

func window(_ kids: Node...) -> Node { Node(["AXRole": "AXWindow"], [Node(["AXRole": "AXGroup"], kids)]) }

@main
enum Runner {
    static func main() {
        let session = "https://remotedesktop.google.com/access/session/1"
        check("tab từ xa", RemoteTab.kind(window: window(page(session)), focused: nil), .remote)
        check("trang thường", RemoteTab.kind(window: window(page("https://github.com/x")), focused: nil), .local)
        // Safari 25/12: đang nối máy thì trang chưa trả lời; coi là trang thường sẽ gõ dấu ở cả hai máy.
        check("trang bận", RemoteTab.kind(window: window(page(session, busy: true)), focused: nil), .unknown)
        check("trang chưa có địa chỉ", RemoteTab.kind(window: window(page(nil)), focused: nil), .unknown)
        check("trang trống", RemoteTab.kind(window: window(page("about:blank")), focused: nil), .unknown)
        check("cửa sổ chưa có trang", RemoteTab.kind(window: window(), focused: nil), .unknown)
        let address = Node(["AXRole": "AXTextField", "AXValue": session])
        check("thanh địa chỉ", RemoteTab.kind(window: window(address, page(nil, busy: true)), focused: nil), .remote)
        let box = Node(["AXRole": "AXTextField"])
        let deep = Node(["AXRole": "AXWebArea", "AXURL": session], [box])
        check("ô đang gõ", RemoteTab.kind(window: Node(["AXRole": "AXWindow"]), focused: box), .remote)
        _ = deep
        let search = page("https://www.google.com/search?q=remotedesktop.google.com")
        check("tìm kiếm", RemoteTab.kind(window: window(search), focused: nil), .local)
        if failures > 0 { exit(1) }
        print("REMOTE_TAB_OK")
    }
}
