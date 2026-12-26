// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import Cocoa
import InputMethodKit

let connectionName = Bundle.main.object(forInfoDictionaryKey: "InputMethodConnectionName") as? String ?? "EnViIMK_Connection"
let bundleIdentifier = Bundle.main.bundleIdentifier ?? "io.github.npst6.EnVi.inputmethod"
let server = IMKServer(name: connectionName, bundleIdentifier: bundleIdentifier)
withExtendedLifetime(server) {
    NSApplication.shared.run()
}
