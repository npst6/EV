cask "ev" do
  version "0.1.0"
  sha256 :no_check

  url "https://github.com/npst6/EV/releases/download/v#{version}/EV-macos-arm64.dmg"
  name "EV"
  desc "100% offline Vietnamese Input Method Engine written in Rust"
  homepage "https://github.com/npst6/EV"

  artifact "EV.app", target: "#{ENV.fetch("HOME")}/Library/Input Methods/EV.app"

  caveats <<~EOS
    Enable EV in System Settings -> Keyboard -> Input Sources -> '+' -> Vietnamese -> EV.
    You may need to log out and log back in for macOS to index the new Input Method.
  EOS
end
