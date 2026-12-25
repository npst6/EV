cask "ev" do
  version "1.0.34"
  sha256 :no_check

  url "https://github.com/npst6/VnKey/releases/download/v#{version}/EnVi-macos-arm64.dmg"
  name "EnVi"
  desc "100% offline Vietnamese Input Method Engine written in Rust (198,261 words)"
  homepage "https://npst6.github.io/VnKey/"

  app "EnVi.app"

  zap trash: [
    "~/Library/Application Support/EV",
    "~/Library/LaunchAgents/io.github.npst6.EnVi.plist",
  ]

  caveats <<~EOS
    Open EnVi from Applications (or Spotlight). Grant Accessibility permission when prompted.
    Keep macOS system keyboard on English (ABC) and toggle Vietnamese/English with Option+Z.
  EOS
end
