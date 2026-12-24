cask "ev" do
  version "1.0.32"
  sha256 :no_check

  url "https://github.com/npst6/VnKey/releases/download/v#{version}/VnKey-macos-arm64.dmg"
  name "EV"
  desc "100% offline Vietnamese Input Method Engine written in Rust (198,261 words)"
  homepage "https://npst6.github.io/VnKey/"

  app "VnKey.app"

  zap trash: [
    "~/Library/Application Support/EV",
    "~/Library/LaunchAgents/io.github.npst6.VnKey.plist",
  ]

  caveats <<~EOS
    Open EV from Applications (or Spotlight). Grant Accessibility permission when prompted.
    Keep macOS system keyboard on English (ABC) and toggle Vietnamese/English with Option+Z.
  EOS
end
