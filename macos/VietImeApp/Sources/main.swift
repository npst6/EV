// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import Cocoa
import InputMethodKit

private let bundleId = Bundle.main.bundleIdentifier ?? "io.github.npst6.inputmethod.EV"
private let connectionName = (Bundle.main.object(forInfoDictionaryKey: "InputMethodConnectionName") as? String)
    ?? "\(bundleId)_Connection"

@MainActor
private var globalServer: IMKServer?

MainActor.assumeIsolated {
    let app = NSApplication.shared
    globalServer = IMKServer(name: connectionName, bundleIdentifier: bundleId)
    app.run()
}
