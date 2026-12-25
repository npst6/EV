// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Các mảnh ghép của cửa sổ Cài đặt: khung nhóm, hàng, đường kẻ, ô biểu tượng, mục cột trái.

import Cocoa

/// Khung nhóm theo Form của macOS (đo trên macOS 27, 25/12): nền xám rất nhạt trên nền cửa sổ, không viền, không bóng.
final class EnViGroupedCardView: NSView {
    override var wantsUpdateLayer: Bool { true }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        layer?.cornerRadius = 12
        layer?.cornerCurve = .continuous
        layer?.masksToBounds = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func updateLayer() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let isDark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            layer?.backgroundColor = NSColor(white: isDark ? 1 : 0, alpha: isDark ? 0.045 : 0.032).cgColor
            layer?.borderWidth = NSWorkspace.shared.accessibilityDisplayShouldIncreaseContrast ? 1 : 0
            layer?.borderColor = NSColor.labelColor.withAlphaComponent(0.5).cgColor
        }
    }
}

/// Interactive row container with subtle hover feedback.
final class AppleInteractiveRowView: NSView {
    private var trackingArea: NSTrackingArea?
    private var isHovered = false {
        didSet { updateHover() }
    }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        layer?.cornerRadius = 10
        layer?.cornerCurve = .continuous
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let ta = trackingArea { removeTrackingArea(ta) }
        let ta = NSTrackingArea(
            rect: bounds,
            options: [.mouseEnteredAndExited, .activeInActiveApp, .inVisibleRect],
            owner: self,
            userInfo: nil
        )
        addTrackingArea(ta)
        trackingArea = ta
    }

    override func mouseEntered(with event: NSEvent) { isHovered = true }
    override func mouseExited(with event: NSEvent) { isHovered = false }
    override func viewDidChangeEffectiveAppearance() { super.viewDidChangeEffectiveAppearance(); updateHover() }

    private func updateHover() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let isDark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            layer?.backgroundColor = isHovered
                ? NSColor.labelColor.withAlphaComponent(isDark ? 0.045 : 0.03).cgColor
                : NSColor.clear.cgColor
        }
    }
}

/// Gốc toạ độ ở trên để nội dung cuộn bắt đầu từ đầu trang.
final class FlippedView: NSView {
    override var isFlipped: Bool { true }
}

/// Nền phẳng một màu của cửa sổ, hoặc nền mờ của cột trái.
final class BackdropView: NSVisualEffectView {
    init(_ material: NSVisualEffectView.Material) {
        super.init(frame: .zero)
        self.material = material
        blendingMode = material == .sidebar ? .behindWindow : .withinWindow
        state = .followsWindowActiveState
        translatesAutoresizingMaskIntoConstraints = false
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }
}

/// Cột trái là một tấm nổi bo góc, thấy mờ màn hình phía sau, như các app của macOS mới.
final class SidebarPanel: NSView {
    private let blur = NSVisualEffectView()
    private static let radius: CGFloat = 16

    init() {
        super.init(frame: .zero)
        wantsLayer = true
        translatesAutoresizingMaskIntoConstraints = false
        blur.material = .sidebar
        blur.blendingMode = .behindWindow
        blur.state = .followsWindowActiveState
        blur.maskImage = Self.mask
        blur.autoresizingMask = [.width, .height]
        addSubview(blur)
        layer?.cornerRadius = Self.radius
        layer?.cornerCurve = .continuous
        layer?.borderWidth = 1
        layer?.shadowOpacity = 1
        layer?.shadowRadius = 6
        layer?.shadowOffset = CGSize(width: 0, height: -1)
        layer?.masksToBounds = false
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    /// Nền mờ xuyên cửa sổ không theo bo góc của lớp, phải cắt bằng ảnh co giãn được.
    private static let mask: NSImage = {
        let side = radius * 2 + 1
        let image = NSImage(size: NSSize(width: side, height: side), flipped: false) { rect in
            NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius).fill()
            return true
        }
        image.capInsets = NSEdgeInsets(top: radius, left: radius, bottom: radius, right: radius)
        image.resizingMode = .stretch
        return image
    }()

    override func layout() {
        super.layout()
        layer?.shadowPath = CGPath(roundedRect: bounds, cornerWidth: Self.radius, cornerHeight: Self.radius, transform: nil)
        paint()
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        paint()
    }

    private func paint() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let isDark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            layer?.borderColor = NSColor(white: isDark ? 1 : 0, alpha: isDark ? 0.1 : 0.06).cgColor
            layer?.shadowColor = NSColor(white: 0, alpha: isDark ? 0.35 : 0.1).cgColor
        }
    }
}

/// Ô màu có biểu tượng trắng, sáng ở trên đậm dần xuống như Cài đặt hệ thống.
final class IconTile: NSView {
    private let gradient = CAGradientLayer()
    private let color: NSColor

    init(symbol: String, color: NSColor, title: String, size: CGFloat = 22) {
        self.color = color
        super.init(frame: .zero)
        wantsLayer = true
        translatesAutoresizingMaskIntoConstraints = false
        gradient.cornerRadius = size * 0.27
        gradient.cornerCurve = .continuous
        layer?.addSublayer(gradient)
        let icon = NSImageView()
        icon.image = NSImage(systemSymbolName: symbol, accessibilityDescription: title)?
            .withSymbolConfiguration(.init(pointSize: size * 0.54, weight: .medium))
        icon.contentTintColor = .white
        icon.translatesAutoresizingMaskIntoConstraints = false
        addSubview(icon)
        NSLayoutConstraint.activate([
            widthAnchor.constraint(equalToConstant: size),
            heightAnchor.constraint(equalToConstant: size),
            icon.centerXAnchor.constraint(equalTo: centerXAnchor),
            icon.centerYAnchor.constraint(equalTo: centerYAnchor),
        ])
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        gradient.frame = bounds
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let top = color.blended(withFraction: 0.22, of: .white) ?? color
            gradient.colors = [top.cgColor, color.cgColor]
        }
        // Lớp nằm dưới biểu tượng, và gốc toạ độ của NSView ở góc dưới.
        gradient.startPoint = CGPoint(x: 0.5, y: 1)
        gradient.endPoint = CGPoint(x: 0.5, y: 0)
        gradient.zPosition = -1
        CATransaction.commit()
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        needsLayout = true
    }
}

/// Đường kẻ dày trọn 1 điểm: dày nửa điểm thì màn hình thường vẽ dòng có dòng không.
final class HairlineDivider: NSView {
    override var wantsUpdateLayer: Bool { true }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        translatesAutoresizingMaskIntoConstraints = false
        heightAnchor.constraint(equalToConstant: 1).isActive = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func updateLayer() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            layer?.backgroundColor = NSColor.separatorColor.cgColor
        }
    }
}

/// Mục ở cột trái, theo kiểu Cài đặt hệ thống: ô màu, biểu tượng trắng, mục đang chọn tô màu nhấn.
final class AppleSidebarRow: NSControl {
    let indexTag: Int
    private let iconBox: IconTile
    private let titleLabel = NSTextField(labelWithString: "")
    private var trackingArea: NSTrackingArea?
    private var isHovered = false {
        didSet { needsDisplay = true; updateAppearance() }
    }
    var isSelectedItem = false {
        didSet { needsDisplay = true; updateAppearance() }
    }

    init(title: String, symbol: String, badgeColor: NSColor, tag: Int, target: AnyObject?, action: Selector?) {
        self.indexTag = tag
        self.iconBox = IconTile(symbol: symbol, color: badgeColor, title: title)
        super.init(frame: .zero)
        self.target = target
        self.action = action
        self.wantsLayer = true
        self.layer?.cornerRadius = 8
        self.layer?.cornerCurve = .continuous
        self.translatesAutoresizingMaskIntoConstraints = false
        self.heightAnchor.constraint(equalToConstant: 32).isActive = true
        self.setAccessibilityElement(true)
        self.setAccessibilityRole(.radioButton)
        self.setAccessibilityTitle(title)

        titleLabel.stringValue = title
        titleLabel.font = NSFont.systemFont(ofSize: 13)
        titleLabel.lineBreakMode = .byTruncatingTail
        titleLabel.translatesAutoresizingMaskIntoConstraints = false

        addSubview(iconBox)
        addSubview(titleLabel)

        NSLayoutConstraint.activate([
            iconBox.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 7),
            iconBox.centerYAnchor.constraint(equalTo: centerYAnchor),
            titleLabel.leadingAnchor.constraint(equalTo: iconBox.trailingAnchor, constant: 7),
            titleLabel.trailingAnchor.constraint(lessThanOrEqualTo: trailingAnchor, constant: -11),
            titleLabel.centerYAnchor.constraint(equalTo: centerYAnchor),
        ])
        updateAppearance()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let ta = trackingArea { removeTrackingArea(ta) }
        let ta = NSTrackingArea(
            rect: bounds,
            options: [.mouseEnteredAndExited, .activeInActiveApp, .inVisibleRect],
            owner: self,
            userInfo: nil
        )
        addTrackingArea(ta)
        trackingArea = ta
    }

    override func mouseEntered(with event: NSEvent) { isHovered = true }
    override func mouseExited(with event: NSEvent) { isHovered = false }
    override func mouseDown(with event: NSEvent) { _ = accessibilityPerformPress() }

    override func accessibilityPerformPress() -> Bool {
        guard let act = action else { return false }
        return NSApp.sendAction(act, to: target, from: self)
    }

    override func accessibilityValue() -> Any? { isSelectedItem ? 1 : 0 }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        updateAppearance()
    }

    private func updateAppearance() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            titleLabel.textColor = isSelectedItem ? .alternateSelectedControlTextColor : .labelColor
            layer?.backgroundColor = isSelectedItem
                ? NSColor.controlAccentColor.cgColor
                : (isHovered ? NSColor.labelColor.withAlphaComponent(0.06).cgColor : NSColor.clear.cgColor)
        }
    }
}
