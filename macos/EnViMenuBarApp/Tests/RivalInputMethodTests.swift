// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import Cocoa

var failures = 0
func check<T: Equatable>(_ name: String, _ got: T, _ want: T) {
    if got != want {
        failures += 1
        print("FAIL \(name): got \(got), want \(want)")
    }
}

func rival(_ id: String, _ name: String, blocks: Bool = true) -> Bool {
    RivalInputMethod.isRival(bundleId: id, name: name, blocksKeys: blocks, ownId: "io.github.npst6.EV")
}

@main
enum Runner {
    static func main() {
        check("ten co chu Viet", rival("com.example.a", "Gõ Tiếng Việt"), true)
        check("ten bo go", rival("com.example.a", "Bộ Gõ Nhanh"), true)
        check("turbo go khong phai bo go", rival("com.example.a", "Turbo Go"), false)
        check("ma app co telex", rival("com.example.Telex", "A"), true)
        check("khong chan phim", rival("com.example.Telex", "A", blocks: false), false)
        check("chinh minh", rival("io.github.npst6.ev", "EnVi Tiếng Việt"), false)
        check("cua macOS", rival("com.apple.inputmethod.Vietnamese", "Vietnamese"), false)
        check("app phim tat", rival("com.example.launcher", "Launcher"), false)
        check("app chia cua so", rival("com.example.windows", "Window Snap"), false)
        check("khong ro ma app", rival("", "Telex"), false)

        let now = Date()
        let justNow = [now, now, now]
        let longAgo = justNow.map { $0.addingTimeInterval(-RivalInputMethod.quitWindow) }
        check("lan dau", RivalInputMethod.mayQuit(previous: [], now: now), true)
        check("tu bat lai mai", RivalInputMethod.mayQuit(previous: justNow, now: now), false)
        check("mo lai sau do", RivalInputMethod.mayQuit(previous: longAgo, now: now), true)
        print(failures == 0 ? "RIVAL_OK" : "RIVAL_FAILED \(failures)")
        exit(failures == 0 ? 0 : 1)
    }
}
