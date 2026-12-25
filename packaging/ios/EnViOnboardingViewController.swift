// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

import UIKit

/// Container App Onboarding & Auto-Update controller for iOS EnVi Keyboard Extension.
///
/// iOS security requires users to enable custom keyboards once in Settings -> EnVi -> Keyboards.
/// EnVi runs with `RequestsOpenAccess = false` (100% offline, zero Full Access required!).
final class EnViOnboardingViewController: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground

        let stack = UIStackView()
        stack.axis = .vertical
        stack.spacing = 16
        stack.translatesAutoresizingMaskIntoConstraints = false

        let title = UILabel()
        title.text = "EnVi — Bàn phím Tiếng Việt"
        title.font = .systemFont(ofSize: 26, weight: .bold)

        let subtitle = UILabel()
        subtitle.text = "100% offline · Không đòi Full Access · Trần RAM 256 KiB chống giết app.\n\nChạm nút bên dưới → Bàn phím → Bật EnVi để dùng ngay trên toàn iPhone/iPad."
        subtitle.numberOfLines = 0
        subtitle.textColor = .secondaryLabel

        let openBtn = UIButton(type: .system)
        openBtn.setTitle("Mở Cài đặt để bật bàn phím EnVi", for: .normal)
        openBtn.titleLabel?.font = .systemFont(ofSize: 16, weight: .semibold)
        openBtn.addTarget(self, action: #selector(openSettings), for: .touchUpInside)

        let updateBtn = UIButton(type: .system)
        updateBtn.setTitle("Kiểm tra phiên bản mới", for: .normal)
        updateBtn.addTarget(self, action: #selector(checkUpdates), for: .touchUpInside)

        stack.addArrangedSubview(title)
        stack.addArrangedSubview(subtitle)
        stack.addArrangedSubview(openBtn)
        stack.addArrangedSubview(updateBtn)
        view.addSubview(stack)

        NSLayoutConstraint.activate([
            stack.centerYAnchor.constraint(equalTo: view.centerYAnchor),
            stack.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 24),
            stack.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -24),
        ])
    }

    @objc private func openSettings() {
        if let url = URL(string: UIApplication.openSettingsURLString) {
            UIApplication.shared.open(url)
        }
    }

    @objc private func checkUpdates() {
        guard let url = URL(string: "https://api.github.com/repos/npst6/VnKey/releases/latest") else { return }
        var req = URLRequest(url: url)
        req.setValue("EnVi-iOS-Updater", forHTTPHeaderField: "User-Agent")
        URLSession.shared.dataTask(with: req) { [weak self] data, _, _ in
            guard let self = self,
                  let data = data,
                  let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let tag = json["tag_name"] as? String else { return }
            let cur = (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String) ?? "1.0.34"
            DispatchQueue.main.async {
                let alert = UIAlertController(
                    title: tag == "v\(cur)" ? "EnVi đang ở bản mới nhất" : "Đã có EnVi \(tag)",
                    message: "Phiên bản hiện tại: v\(cur). Bản App Store sẽ tự động cập nhật nền.",
                    preferredStyle: .alert
                )
                alert.addAction(UIAlertAction(title: "OK", style: .default))
                self.present(alert, animated: true)
            }
        }.resume()
    }
}
