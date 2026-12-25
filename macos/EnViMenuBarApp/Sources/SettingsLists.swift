// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Danh sách trong thẻ (từ gõ tắt, ứng dụng): thẻ cao đúng bằng số mục, trống thì hiện câu hướng dẫn.

import Cocoa

/// Bảng đặt thẳng trong thẻ, không có khung cuộn riêng: cả trang cuộn chung, và chỉ hàng đang thấy mới được dựng
/// nên nhập hàng nghìn từ gõ tắt vẫn nhẹ.
final class CardListView: NSView {
    let table = NSTableView()
    private let emptyLabel = NSTextField(wrappingLabelWithString: "")
    private var height: NSLayoutConstraint?
    private let rowHeight: CGFloat

    init(emptyText: String, rowHeight: CGFloat, owner: NSTableViewDataSource & NSTableViewDelegate) {
        self.rowHeight = rowHeight
        super.init(frame: .zero)
        translatesAutoresizingMaskIntoConstraints = false
        let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("muc"))
        column.resizingMask = .autoresizingMask
        table.addTableColumn(column)
        table.headerView = nil
        table.style = .fullWidth
        table.backgroundColor = .clear
        table.intercellSpacing = .zero
        table.columnAutoresizingStyle = .uniformColumnAutoresizingStyle
        table.rowHeight = rowHeight
        table.focusRingType = .none
        table.translatesAutoresizingMaskIntoConstraints = false
        table.dataSource = owner
        table.delegate = owner
        emptyLabel.stringValue = emptyText
        emptyLabel.font = .systemFont(ofSize: 12)
        emptyLabel.textColor = .secondaryLabelColor
        emptyLabel.alignment = .center
        emptyLabel.translatesAutoresizingMaskIntoConstraints = false
        addSubview(table)
        addSubview(emptyLabel)
        let height = heightAnchor.constraint(equalToConstant: rowHeight)
        self.height = height
        NSLayoutConstraint.activate([
            height,
            table.topAnchor.constraint(equalTo: topAnchor),
            table.leadingAnchor.constraint(equalTo: leadingAnchor),
            table.trailingAnchor.constraint(equalTo: trailingAnchor),
            table.bottomAnchor.constraint(equalTo: bottomAnchor),
            emptyLabel.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 24),
            emptyLabel.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -24),
            emptyLabel.centerYAnchor.constraint(equalTo: centerYAnchor),
        ])
        reload()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    func reload() {
        table.reloadData()
        let count = table.numberOfRows
        emptyLabel.isHidden = count > 0
        table.isHidden = count == 0
        height?.constant = count == 0 ? 64 : CGFloat(count) * rowHeight
    }
}

/// Nền hàng: rê chuột sáng nhẹ, chọn thì tô màu nhấn, giữa hai hàng có đường kẻ thụt vào như các thẻ khác.
final class CardListRowView: NSTableRowView {
    private var hoverArea: NSTrackingArea?
    var isLast = false
    private(set) var isHovered = false {
        didSet {
            needsDisplay = true
            refreshCell()
        }
    }

    override var isSelected: Bool { didSet { refreshCell() } }

    private func refreshCell() {
        for case let cell as CardListCell in subviews {
            cell.update(selected: isSelected, showsRemove: isHovered || isSelected)
        }
    }

    override func didAddSubview(_ subview: NSView) {
        super.didAddSubview(subview)
        refreshCell()
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let area = hoverArea { removeTrackingArea(area) }
        let area = NSTrackingArea(
            rect: .zero, options: [.mouseEnteredAndExited, .activeInActiveApp, .inVisibleRect], owner: self, userInfo: nil
        )
        addTrackingArea(area)
        hoverArea = area
    }

    override func mouseEntered(with event: NSEvent) { isHovered = true }
    override func mouseExited(with event: NSEvent) { isHovered = false }

    /// Bảng tự thụt ô vào vài điểm tùy bản macOS; trải kín hàng để chữ thẳng cột với các hàng khác của thẻ.
    override func layout() {
        super.layout()
        for case let cell as CardListCell in subviews { cell.frame = bounds }
    }

    override func drawBackground(in dirtyRect: NSRect) {
        if isHovered, !isSelected {
            NSColor.labelColor.withAlphaComponent(0.035).setFill()
            bounds.fill()
        }
        guard !isLast, !isSelected else { return }
        NSColor.separatorColor.setFill()
        NSRect(x: 14, y: bounds.maxY - 1, width: bounds.width - 28, height: 1).fill()
    }

    override func drawSelection(in dirtyRect: NSRect) {
        NSColor.controlAccentColor.setFill()
        NSBezierPath(roundedRect: bounds.insetBy(dx: 5, dy: 2), xRadius: 8, yRadius: 8).fill()
    }

    override var interiorBackgroundStyle: NSView.BackgroundStyle { isSelected ? .emphasized : .normal }
}

/// Một mục: biểu tượng (nếu có), tên, dòng phụ, nút xóa hiện khi rê chuột hoặc khi mục đang được chọn.
final class CardListCell: NSView {
    private let title: NSTextField
    private let detail: NSTextField
    private let remove: NSButton
    private let onRemove: () -> Void

    init(icon: NSImage?, title: String, detail: String, removeLabel: String, onRemove: @escaping () -> Void) {
        self.title = NSTextField(labelWithString: title)
        self.detail = NSTextField(labelWithString: detail)
        let image = NSImage(systemSymbolName: "minus.circle.fill", accessibilityDescription: removeLabel) ?? NSImage()
        remove = NSButton(image: image, target: nil, action: nil)
        self.onRemove = onRemove
        super.init(frame: .zero)
        remove.isBordered = false
        remove.toolTip = removeLabel
        remove.target = self
        remove.action = #selector(removeClicked)
        self.title.font = .systemFont(ofSize: 13, weight: icon == nil ? .medium : .regular)
        self.detail.font = .systemFont(ofSize: icon == nil ? 13 : 11)
        // Gõ tắt nhiều dòng chỉ hiện dòng đầu, nội dung đầy đủ ở chú thích khi rê chuột.
        self.detail.stringValue = detail.replacingOccurrences(of: "\n", with: " ⏎ ")
        toolTip = detail
        for label in [self.title, self.detail] {
            label.lineBreakMode = .byTruncatingTail
            label.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        }
        for view in [self.title, self.detail, remove] {
            view.translatesAutoresizingMaskIntoConstraints = false
            addSubview(view)
        }
        var left = leadingAnchor
        if let icon {
            let picture = NSImageView(image: icon)
            picture.imageScaling = .scaleProportionallyUpOrDown
            picture.translatesAutoresizingMaskIntoConstraints = false
            addSubview(picture)
            NSLayoutConstraint.activate([
                picture.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 12),
                picture.centerYAnchor.constraint(equalTo: centerYAnchor),
                picture.widthAnchor.constraint(equalToConstant: 28),
                picture.heightAnchor.constraint(equalToConstant: 28),
                self.title.leadingAnchor.constraint(equalTo: picture.trailingAnchor, constant: 9),
                self.title.trailingAnchor.constraint(lessThanOrEqualTo: remove.leadingAnchor, constant: -10),
            ])
            left = picture.trailingAnchor
        } else {
            NSLayoutConstraint.activate([
                self.title.leadingAnchor.constraint(equalTo: left, constant: 14),
                self.title.widthAnchor.constraint(equalToConstant: 112),
            ])
        }
        let hasTwoLines = icon != nil && !detail.isEmpty
        NSLayoutConstraint.activate([
            self.title.centerYAnchor.constraint(equalTo: centerYAnchor, constant: hasTwoLines ? -8 : 0),
            self.detail.centerYAnchor.constraint(equalTo: centerYAnchor, constant: hasTwoLines ? 8 : 0),
            self.detail.leadingAnchor.constraint(
                equalTo: icon == nil ? self.title.trailingAnchor : self.title.leadingAnchor, constant: icon == nil ? 12 : 0
            ),
            self.detail.trailingAnchor.constraint(lessThanOrEqualTo: remove.leadingAnchor, constant: -10),
            remove.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -14),
            remove.centerYAnchor.constraint(equalTo: centerYAnchor),
            remove.widthAnchor.constraint(equalToConstant: 20),
        ])
        update(selected: false, showsRemove: false)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    func update(selected: Bool, showsRemove: Bool) {
        title.textColor = selected ? .alternateSelectedControlTextColor : .labelColor
        detail.textColor = selected ? .alternateSelectedControlTextColor : .secondaryLabelColor
        remove.contentTintColor = selected ? .alternateSelectedControlTextColor : .secondaryLabelColor
        remove.alphaValue = showsRemove ? 1 : 0
    }

    @objc private func removeClicked() { onRemove() }
}
