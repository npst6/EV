# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Phần vẽ của cửa sổ Cài đặt Linux (GTK 3). Số đo và màu theo docs/guides/GIAO-DIEN.md."""

from __future__ import annotations

import pathlib
import sys

import gi  # type: ignore[import-not-found]

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, GdkPixbuf, Gio, GLib, Gtk, Pango  # noqa: E402  # type: ignore[import-not-found]

import ev_settings_data as data  # noqa: E402  # type: ignore[import-not-found]

WIDTH, HEIGHT = 776, 520
SIDE_MARGIN, SIDE_WIDTH, PAGE_MARGIN = 8, 184, 20
# Một bề rộng thẻ cho mọi trang; thanh cuộn kiểu phủ nên không ăn mất chỗ.
CARD_WIDTH = WIDTH - SIDE_MARGIN - SIDE_WIDTH - 2 * PAGE_MARGIN


def stylesheet(dark: bool, motion: bool) -> str:
    c = {name: shades[1 if dark else 0] for name, shades in data.PALETTE.items()}
    hair = "rgba(255,255,255,0.08)" if dark else "rgba(0,0,0,0.06)"
    seg_bg = "#48484A" if dark else "#FFFFFF"
    seg_shadow = "0 1px 2px rgba(0,0,0,0.28)" if dark else "0 1px 2px rgba(0,0,0,0.12)"
    card_shadow = "0 2px 8px rgba(0,0,0,0.28)" if dark else "0 1px 4px rgba(0,0,0,0.06)"
    move = "180ms" if motion else "0ms"
    tiles = "".join(
        f".tile.{n} {{ background-image: linear-gradient(to bottom, mix({c[n]}, #FFFFFF, 0.22), {c[n]}); }}\n"
        for n in ("blue", "indigo", "green", "gray", "teal")
    )
    return f"""
window.envi {{ background: {c['window']}; color: {c['text']}; }}
.envi label {{ color: {c['text']}; font-size: 13px; }}
.envi label.sub {{ color: {c['text2']}; font-size: 11px; }}
.envi label.title {{ font-size: 22px; font-weight: bold; letter-spacing: -0.3px; }}
.envi label.group {{ font-weight: 600; }}
.envi label.bold {{ font-weight: 600; }}
.envi label.second {{ color: {c['text2']}; }}
.envi label.pill {{ color: {c['text2']}; font-size: 11px; font-weight: 600; padding: 2px 10px;
  border-radius: 99px; background: {c['button']}; border: 1px solid {hair}; }}
.side {{ background: {c['side']}; border-radius: 16px; border: 1px solid {hair}; box-shadow: {card_shadow}; }}
.envi list, .envi list row {{ background: transparent; }}
.envi .side list row {{ min-height: 32px; border-radius: 8px; margin-bottom: 2px; padding: 0 5px; }}
.envi .side list row:hover {{ background: {c['hover']}; }}
.envi .side list row:selected {{ background: {c['accent']}; }}
.envi .side list row:selected label {{ color: #FFFFFF; font-weight: 600; }}
.tile {{ border-radius: 6px; min-width: 22px; min-height: 22px;
  box-shadow: inset 0 0 0 1px rgba(255,255,255,0.24); }}
.envi .side list row:selected .tile {{ box-shadow: inset 0 0 0 1px rgba(255,255,255,0.48); }}
.tile.big {{ border-radius: 10px; min-width: 40px; min-height: 40px; }}
.envi .tile image {{ color: #FFFFFF; }}
{tiles}
.card {{ background: {c['card']}; border-radius: 12px; border: 1px solid {hair}; box-shadow: {card_shadow}; }}
.hc .card, .hc .side {{ border: 1px solid {c['text']}; }}
.envi .item:hover, .envi .card list row:hover {{ background: {c['hover']}; }}
.item.first, .card list row:first-child {{ border-radius: 12px 12px 0 0; }}
.item.last {{ border-radius: 0 0 12px 12px; }}
.item.first.last {{ border-radius: 12px; }}
.envi .card list row:selected {{ background: {c['button']}; }}
.sep {{ background: {c['line']}; min-height: 1px; }}
.envi switch {{ min-width: 38px; min-height: 22px; padding: 2px 1px; margin: 0; border: none; border-radius: 11px;
  background: {c['off']}; box-shadow: inset 0 1px 2px rgba(0,0,0,0.10); transition: background-color {move}; }}
.envi switch:checked {{ background: {c['accent']}; }}
.envi switch slider {{ min-width: 18px; min-height: 18px; margin: 0; padding: 0; border: none; border-radius: 9px;
  background: #FFFFFF; box-shadow: 0 1px 3px rgba(0,0,0,0.28); }}
.envi switch image {{ color: transparent; -gtk-icon-shadow: none; }}
.envi switch.big {{ min-width: 46px; min-height: 26px; border-radius: 13px; }}
.envi switch.big slider {{ min-width: 22px; min-height: 22px; border-radius: 11px; }}
.envi button {{ min-height: 24px; min-width: 0; padding: 0 10px; border: 1px solid {hair}; border-radius: 7px;
  background: {c['button']}; box-shadow: none; text-shadow: none; transition: background-color {move}; }}
.envi button:hover {{ background: {c['off']}; }}
.envi button.primary {{ background: {c['accent']}; border: none; }}
.envi button.primary label {{ color: #FFFFFF; font-weight: 600; }}
.envi .seg {{ background: {c['button']}; border-radius: 8px; padding: 2px; border: 1px solid {hair}; }}
.envi .seg button {{ background: transparent; border: none; border-radius: 6px; min-height: 22px; }}
.envi .seg button:checked {{ background: {seg_bg}; box-shadow: {seg_shadow}; border: 1px solid {hair}; }}
.envi .seg button:checked label {{ color: {c['text']}; font-weight: 600; }}
.envi entry {{ min-height: 26px; padding: 0 8px; border-radius: 7px; border: 1px solid {c['line']};
  background: {c['window']}; color: {c['text']}; box-shadow: none; font-size: 13px; }}
.envi entry:focus {{ border-color: {c['accent']}; }}
.envi button:focus, .envi switch:focus, .envi row:focus {{ outline: 2px solid {c['accent']}; outline-offset: -2px; }}
.envi button.del {{ opacity: 0; }}
.envi row:hover button.del, .envi row:selected button.del, .envi button.del:focus {{ opacity: 1; }}
"""


class Theme:
    """Sáng / Tối theo máy (cổng XDG, rồi GNOME, rồi tên theme), đổi ngay khi máy đổi."""

    def __init__(self, changed) -> None:
        self.changed = changed
        self.settings = Gtk.Settings.get_default()
        self.system_theme = self.settings.get_property("gtk-theme-name") or ""
        self.prefer_dark = bool(self.settings.get_property("gtk-application-prefer-dark-theme"))
        self.high_contrast = "highcontrast" in self.system_theme.lower()
        self.motion = bool(self.settings.get_property("gtk-enable-animations"))
        self.provider = Gtk.CssProvider()
        Gtk.StyleContext.add_provider_for_screen(
            Gdk.Screen.get_default(), self.provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION + 1
        )
        self.portal = self.gnome = None
        try:
            self.portal = Gio.DBusProxy.new_for_bus_sync(
                Gio.BusType.SESSION, Gio.DBusProxyFlags.DO_NOT_LOAD_PROPERTIES, None,
                "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.Settings", None,
            )
            self.portal.connect("g-signal", self._portal_signal)
        except GLib.Error:
            self.portal = None
        source = Gio.SettingsSchemaSource.get_default()
        schema = source.lookup("org.gnome.desktop.interface", True) if source else None
        if schema and schema.has_key("color-scheme"):
            self.gnome = Gio.Settings.new("org.gnome.desktop.interface")
            self.gnome.connect("changed::color-scheme", lambda *_: self.changed())
        if not self.high_contrast:
            # Theme lạ hay đè kích thước công tắc, nút; lấy Adwaita làm nền cho khớp số đo.
            self.settings.set_property("gtk-theme-name", "Adwaita")

    def _portal_signal(self, _proxy, _sender, signal: str, params) -> None:
        if (
            signal == "SettingChanged"
            and len(params) >= 2
            and params[0] == "org.freedesktop.appearance"
            and params[1] == "color-scheme"
        ):
            self.changed()

    def system_dark(self) -> bool:
        if self.portal is not None:
            try:
                args = GLib.Variant("(ss)", ("org.freedesktop.appearance", "color-scheme"))
                value = self.portal.call_sync("Read", args, Gio.DBusCallFlags.NONE, 500, None).unpack()[0]
                if value in (1, 2):
                    return value == 1
            except GLib.Error:
                self.portal = None
        if self.gnome is not None and self.gnome.get_string("color-scheme") == "prefer-dark":
            return True
        return self.prefer_dark or self.system_theme.lower().endswith("dark")

    def apply(self, mode: int) -> None:
        dark = self.system_dark() if mode == 0 else mode == 2
        self.settings.set_property("gtk-application-prefer-dark-theme", dark)
        self.provider.load_from_data(stylesheet(dark, self.motion).encode("utf-8"))


def styled(widget, *classes: str):
    for name in classes:
        widget.get_style_context().add_class(name)
    return widget


def label(text: str, *classes: str, wrap: bool = True) -> Gtk.Label:
    widget = Gtk.Label(label=text, xalign=0)
    if wrap:
        widget.set_line_wrap(True)
        widget.set_max_width_chars(24)
    return styled(widget, *classes)


def named(widget, name: str, description: str = ""):
    """Tên cho trình đọc màn hình."""
    accessible = widget.get_accessible()
    accessible.set_name(name)
    if description:
        accessible.set_description(description)
    return widget


def tile(icon: str, color: str, big: bool = False) -> Gtk.Box:
    box = styled(Gtk.Box(), "tile", color, *(["big"] if big else []))
    image = Gtk.Image.new_from_icon_name(icon, Gtk.IconSize.MENU)
    image.set_pixel_size(22 if big else 14)
    box.set_center_widget(image)
    box.set_valign(Gtk.Align.CENTER)
    box.set_halign(Gtk.Align.CENTER)
    return box


def button(text: str, action, *classes: str) -> Gtk.Button:
    widget = styled(Gtk.Button(label=text), *classes)
    widget.set_valign(Gtk.Align.CENTER)
    widget.connect("clicked", lambda _w: action())
    return widget


def item(left, title: str, subtitle: str | None, *controls) -> Gtk.EventBox:
    """Một hàng trong thẻ: cao 52 nếu có dòng phụ, 42 nếu không; lề trong 14."""
    row = styled(Gtk.EventBox(), "item")
    box = Gtk.Box(spacing=10, margin_start=14, margin_end=14)
    box.set_size_request(-1, 52 if subtitle else 42)
    if left is not None:
        box.pack_start(left, False, False, 0)
    texts = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2, valign=Gtk.Align.CENTER,
                    margin_top=4, margin_bottom=4)
    texts.pack_start(label(title), False, False, 0)
    if subtitle:
        texts.pack_start(label(subtitle, "sub"), False, False, 0)
    box.pack_start(texts, True, True, 0)
    for control in reversed(controls):
        control.set_valign(Gtk.Align.CENTER)
        box.pack_end(control, False, False, 0)
    row.add(box)
    row.add_events(Gdk.EventMask.ENTER_NOTIFY_MASK | Gdk.EventMask.LEAVE_NOTIFY_MASK)
    row.connect("enter-notify-event", lambda w, _e: w.set_state_flags(Gtk.StateFlags.PRELIGHT, False))
    row.connect("leave-notify-event", lambda w, e: e.detail != Gdk.NotifyType.INFERIOR
                and w.unset_state_flags(Gtk.StateFlags.PRELIGHT))
    return row


def separator() -> Gtk.Box:
    line = styled(Gtk.Box(margin_start=14, margin_end=14), "sep")
    line.set_size_request(-1, 1)
    return line


def empty_card() -> Gtk.Box:
    box = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL), "card")
    box.set_size_request(CARD_WIDTH, -1)
    return box


def card(rows: list) -> Gtk.Box:
    box = empty_card()
    for index, row in enumerate(rows):
        if index:
            box.pack_start(separator(), False, False, 0)
        if index == 0:
            styled(row, "first")
        if index == len(rows) - 1:
            styled(row, "last")
        box.pack_start(row, False, False, 0)
    return box


def list_row(child, name: str, description: str = "") -> Gtk.ListBoxRow:
    row = Gtk.ListBoxRow()
    row.add(child)
    return named(row, name, description)


def hint_row(text: str) -> Gtk.ListBoxRow:
    """Danh sách trống: thẻ co lại, chỉ còn một câu hướng dẫn."""
    hint = label(text, "second")
    for edge in ("top", "bottom", "start", "end"):
        hint.set_property(f"margin-{edge}", 14)
    row = Gtk.ListBoxRow(selectable=False, activatable=False)
    row.add(hint)
    return row


def wm_class_of(app) -> str:
    startup = app.get_startup_wm_class() if hasattr(app, "get_startup_wm_class") else None
    return startup or (app.get_id() or "").removesuffix(".desktop")


class SettingsWindow:
    def __init__(self, store: data.Store | None = None) -> None:
        self.store = store or data.Store()
        self.config = self.store.load()
        self.page = 0
        self.window = styled(Gtk.Window(), "envi")
        self.window.set_resizable(False)
        self.window.set_size_request(WIDTH, HEIGHT)
        self.window.set_position(Gtk.WindowPosition.CENTER)
        self.window.set_icon_name("ev")
        self.window.connect("key-press-event", self._key)
        self.theme = Theme(self.apply_theme)
        if self.theme.high_contrast:
            styled(self.window, "hc")
        self.apply_theme()
        self.build()

    def apply_theme(self) -> None:
        self.theme.apply(data.value_of(self.config, data.APPEARANCE))

    def t(self, pair: tuple[str, str]) -> str:
        return data.tr(pair, self.en)

    # ---- Khung ----

    def build(self) -> None:
        self.en = data.is_english(data.LANGUAGE_VALUES[data.value_of(self.config, data.LANGUAGE)])
        old = self.window.get_child()
        if old is not None:
            old.destroy()
        self.window.set_title(self.t(data.TEXT["title"]))

        root = Gtk.Box()
        side = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL), "side")
        side.set_size_request(SIDE_WIDTH, -1)
        for edge in ("top", "bottom", "start"):
            side.set_property(f"margin-{edge}", SIDE_MARGIN)
        inner = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14)
        for edge in ("top", "bottom", "start", "end"):
            inner.set_property(f"margin-{edge}", 10)
        side.pack_start(inner, True, True, 0)
        brand = Gtk.Box(spacing=9)
        brand.pack_start(Gtk.Image.new_from_pixbuf(self._app_icon(34)), False, False, 0)
        brand.pack_start(label("EnVi", "bold", wrap=False), False, False, 0)
        inner.pack_start(brand, False, False, 0)

        self.nav = Gtk.ListBox()
        self.stack = Gtk.Stack()
        self.stack.set_transition_type(
            Gtk.StackTransitionType.CROSSFADE if self.theme.motion else Gtk.StackTransitionType.NONE
        )
        self.stack.set_transition_duration(120)
        builders = (self._typing, self._macros, self._apps, self._system, self._about)
        for (key, vi, en, icon, color), build_page in zip(data.PAGES, builders):
            title = self.t((vi, en))
            entry = Gtk.Box(spacing=8)
            entry.pack_start(tile(icon, color), False, False, 0)
            entry.pack_start(label(title, wrap=False), False, False, 0)
            self.nav.add(list_row(entry, title))
            self.stack.add_named(self._scrolled(title if key != "about" else None, build_page()), key)
        inner.pack_start(self.nav, False, False, 0)
        root.pack_start(side, False, False, 0)
        root.pack_start(self.stack, True, True, 0)
        self.window.add(root)
        root.show_all()
        self.nav.connect("row-selected", self._selected)
        self.show_page(self.page)

    def _scrolled(self, title: str | None, blocks: list) -> Gtk.ScrolledWindow:
        page = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14, margin_top=16, margin_bottom=18,
                       margin_start=PAGE_MARGIN, margin_end=PAGE_MARGIN)
        if title:
            page.pack_start(label(title, "title"), False, False, 0)
        for block in blocks:
            page.pack_start(block, False, False, 0)
        scroll = Gtk.ScrolledWindow()
        scroll.set_overlay_scrolling(True)
        scroll.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        scroll.add(page)
        return scroll

    def _group(self, title: str, body, actions: tuple = ()) -> Gtk.Box:
        group = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        head = Gtk.Box(spacing=6)
        head.pack_start(label(title, "group"), True, True, 0)
        for action in reversed(actions):
            head.pack_end(action, False, False, 0)
        group.pack_start(head, False, False, 0)
        group.pack_start(body, False, False, 0)
        return group

    def show_page(self, index: int) -> None:
        self.page = index
        self.nav.select_row(self.nav.get_row_at_index(index))
        self.stack.set_visible_child_name(data.PAGES[index][0])

    def _selected(self, _list, row) -> None:
        if row is not None:
            self.page = row.get_index()
            self.stack.set_visible_child_name(data.PAGES[self.page][0])

    def _key(self, _window, event) -> bool:
        ctrl = event.state & Gdk.ModifierType.CONTROL_MASK
        if event.keyval == Gdk.KEY_Escape or (ctrl and event.keyval in (Gdk.KEY_w, Gdk.KEY_W)):
            self.window.close()
            return True
        if ctrl and Gdk.KEY_1 <= event.keyval <= Gdk.KEY_5:
            self.show_page(event.keyval - Gdk.KEY_1)
            return True
        return False

    def _app_icon(self, size: int):
        here = pathlib.Path(__file__).resolve().parent
        # Trong kho mã / đã cài (../lib/ev-ime -> ../share/icons).
        for path in (here / "ev.png", here.parent.parent / "share/icons/hicolor/256x256/apps/ev.png"):
            if path.is_file():
                try:
                    return GdkPixbuf.Pixbuf.new_from_file_at_size(str(path), size, size)
                except GLib.Error:
                    continue
        try:
            return Gtk.IconTheme.get_default().load_icon("input-keyboard", size, Gtk.IconLookupFlags.FORCE_SIZE)
        except GLib.Error:
            return None

    # ---- Ghi ----

    def apply(self, write) -> bool:
        """Đổi là có hiệu lực ngay: ghi tệp rồi báo bộ gõ. Ghi hỏng thì nói thật."""
        try:
            self.config = write()
        except (OSError, ValueError) as exc:
            self.message(self.t(data.TEXT["save_failed"]).format(exc))
            return False
        data.notify_engine()
        return True

    def message(self, text: str) -> None:
        dialog = Gtk.MessageDialog(transient_for=self.window, modal=True, message_type=Gtk.MessageType.INFO,
                                   buttons=Gtk.ButtonsType.OK, text=text)
        styled(dialog, "envi").run()
        dialog.destroy()

    def rebuild(self) -> None:
        # Hoãn lại: không phá widget ngay trong tín hiệu của chính nó.
        GLib.idle_add(lambda: self.build() and False)

    def _changed(self, row: data.Row, value) -> None:
        if value == data.value_of(self.config, row):
            return
        ok = self.apply(lambda: data.set_value(self.store, row, value))
        if not ok or row.key == "uiLanguage":
            self.rebuild()
        elif row.key == "appearanceMode":
            self.apply_theme()

    # ---- Điều khiển ----

    def control(self, row: data.Row):
        current = data.value_of(self.config, row)
        if row.kind == "switch":
            widget = Gtk.Switch(active=current)
            widget.connect("notify::active", lambda w, _p: self._changed(row, w.get_active()))
        elif row.kind == "choice":
            widget = Gtk.ComboBoxText()
            for option in row.options:
                widget.append_text(self.t(option))
            widget.set_active(current)
            widget.connect("changed", lambda w: self._changed(row, w.get_active()))
        else:
            widget = styled(Gtk.Box(), "seg")
            first = None
            for index, option in enumerate(row.options):
                choice = Gtk.RadioButton.new_with_label_from_widget(first, self.t(option))
                first = first or choice
                choice.set_mode(False)
                choice.set_active(index == current)
                choice.connect("toggled", lambda w, i=index: w.get_active() and self._changed(row, i))
                widget.pack_start(choice, False, False, 0)
        widget.set_halign(Gtk.Align.END)
        return named(widget, self.t(row.title), self.t(row.subtitle) if row.subtitle else "")

    def setting(self, row: data.Row) -> Gtk.EventBox:
        subtitle = self.t(row.subtitle) if row.subtitle else None
        return item(None, self.t(row.title), subtitle, self.control(row))

    # ---- Trang ----

    def _typing(self) -> list:
        head = item(tile("input-keyboard-symbolic", "blue", big=True), self.t(data.ENABLED.title),
                    self.t(data.ENABLED.subtitle), styled(self.control(data.ENABLED), "big"))
        # Tách thẻ đầu "Gõ tiếng Việt" và nhóm Cơ bản (Kiểu gõ + Phím chuyển) khớp Windows & macOS.
        blocks = [card([head]), card([self.setting(r) for r in data.TYPING_GROUPS[0][1]])]
        for title, rows in data.TYPING_GROUPS[1:]:
            blocks.append(self._group(self.t(title), card([self.setting(r) for r in rows])))
        return blocks

    def _macros(self) -> list:
        listing = Gtk.ListBox()
        entry_key = Gtk.Entry(placeholder_text=self.t(data.TEXT["shortcut"]), width_chars=14,
                              valign=Gtk.Align.CENTER)
        entry_value = Gtk.Entry(placeholder_text=self.t(data.TEXT["replacement"]), valign=Gtk.Align.CENTER)
        named(entry_key, self.t(data.TEXT["shortcut"]))
        named(entry_value, self.t(data.TEXT["replacement"]))

        def fill() -> None:
            for child in listing.get_children():
                child.destroy()
            macros = data.macros_of(self.config)
            for key in sorted(macros):
                box = Gtk.Box(spacing=12, margin_start=14, margin_end=14)
                box.set_size_request(-1, 42)
                name = label(key, "bold", wrap=False)
                name.set_width_chars(12)
                name.set_max_width_chars(12)
                name.set_ellipsize(Pango.EllipsizeMode.END)
                text = label(macros[key], "second")
                box.pack_start(name, False, False, 0)
                box.pack_start(text, True, True, 0)
                row = list_row(box, key, macros[key])
                row.macro_key = key
                listing.add(row)
            if not macros:
                listing.add(hint_row(self.t(data.TEXT["macro_empty"])))
            listing.show_all()

        def add() -> None:
            key, value = entry_key.get_text().strip(), entry_value.get_text().strip()
            if key and value and self.apply(lambda: data.add_macros(self.store, {key: value})):
                entry_key.set_text("")
                entry_value.set_text("")
                entry_key.grab_focus()
                fill()

        def remove() -> None:
            row = listing.get_selected_row()
            key = getattr(row, "macro_key", None)
            if key is not None and self.apply(lambda: data.remove_macro(self.store, key)):
                fill()

        def import_file() -> None:
            path = self._choose(Gtk.FileChooserAction.OPEN, data.TEXT["import"])
            if not path:
                return
            incoming = data.read_import(path)
            if incoming is None:
                self.message(self.t(data.TEXT["import_bad"]))
            elif not incoming:
                self.message(self.t(data.TEXT["import_none"]))
            elif self.apply(lambda: data.add_macros(self.store, incoming)):
                fill()
                self.message(self.t(data.TEXT["imported"]).format(len(incoming)))

        def export_file() -> None:
            path = self._choose(Gtk.FileChooserAction.SAVE, data.TEXT["export"])
            if not path:
                return
            try:
                pathlib.Path(path).write_text(data.format_macros(data.macros_of(self.config)), encoding="utf-8")
            except OSError:
                self.message(self.t(data.TEXT["export_bad"]))

        def delete_key(_widget, event) -> bool:
            if event.keyval != Gdk.KEY_Delete:
                return False
            remove()
            return True

        listing.connect("key-press-event", delete_key)
        entry_key.connect("activate", lambda _w: add())
        entry_value.connect("activate", lambda _w: add())
        new = Gtk.Box(spacing=8, margin_start=14, margin_end=14)
        new.set_size_request(-1, 44)
        new.pack_start(entry_key, False, False, 0)
        new.pack_start(entry_value, True, True, 0)
        new.pack_start(button(self.t(data.TEXT["add"]), add, "primary"), False, False, 0)
        fill()
        holder = empty_card()
        for widget in (listing, separator(), new):
            holder.pack_start(widget, False, False, 0)
        actions = (
            button(self.t(data.TEXT["import"]), import_file),
            button(self.t(data.TEXT["export"]), export_file),
            button(self.t(data.TEXT["delete"]), remove),
        )
        return [card([self.setting(data.MACRO_ENABLED)]),
                self._group(self.t(data.TEXT["macro_list"]), holder, actions)]

    def _choose(self, action, title) -> str | None:
        dialog = Gtk.FileChooserNative.new(self.t(title), self.window, action, None, None)
        if action == Gtk.FileChooserAction.SAVE:
            dialog.set_current_name("envi-go-tat.txt")
            dialog.set_do_overwrite_confirmation(True)
        path = dialog.get_filename() if dialog.run() == Gtk.ResponseType.ACCEPT else None
        dialog.destroy()
        return path

    def _apps(self) -> list:
        installed = [a for a in Gio.AppInfo.get_all() if a.should_show()]
        by_token = {}
        for app in installed:
            stem = (app.get_id() or "").removesuffix(".desktop")
            for name in (wm_class_of(app), stem, stem.rsplit(".", 1)[-1]):
                if name:
                    by_token.setdefault(data.app_token(name).lower(), app)

        def title_of(token: str) -> str:
            app = by_token.get(token.lower())
            return app.get_display_name() if app else token

        def icon_of(token: str) -> Gtk.Image:
            app = by_token.get(token.lower())
            icon = app.get_icon() if app else None
            if icon:
                image = Gtk.Image.new_from_gicon(icon, Gtk.IconSize.LARGE_TOOLBAR)
            else:
                image = Gtk.Image.new_from_icon_name("application-x-executable", Gtk.IconSize.LARGE_TOOLBAR)
            image.set_pixel_size(24)
            return image

        listing = Gtk.ListBox()

        def fill() -> None:
            for child in listing.get_children():
                child.destroy()
            apps = data.bypass_of(self.config)
            for token in apps:
                name = title_of(token)
                box = Gtk.Box(spacing=10, margin_start=14, margin_end=14)
                box.set_size_request(-1, 42)
                box.pack_start(icon_of(token), False, False, 0)
                box.pack_start(label(name), True, True, 0)
                drop = button(self.t(data.TEXT["delete"]), lambda a=token: remove(a), "del")
                box.pack_end(named(drop, f"{self.t(data.TEXT['delete'])} {name}"), False, False, 0)
                row = list_row(box, name)
                row.token = token
                listing.add(row)
            if not apps:
                listing.add(hint_row(self.t(data.TEXT["apps_empty"])))
            listing.show_all()

        def remove(token: str) -> None:
            if self.apply(lambda: data.set_bypass(self.store, token, False)):
                # Nút đang bấm nằm trong hàng sắp xóa: đợi tín hiệu xong rồi mới vẽ lại.
                GLib.idle_add(lambda: fill() and False)

        def add() -> None:
            token = picker.get_active_id()
            if token and self.apply(lambda: data.set_bypass(self.store, token, True)):
                fill()

        def delete_key(_widget, event) -> bool:
            token = getattr(listing.get_selected_row(), "token", None)
            if event.keyval != Gdk.KEY_Delete or not token:
                return False
            remove(token)
            return True

        running = data.running_apps()
        if running:
            source, choices = data.TEXT["apps_open"], running
        else:
            source = data.TEXT["apps_installed"]
            choices = sorted({data.app_token(wm_class_of(a)) for a in installed if wm_class_of(a)},
                             key=lambda x: title_of(x).lower())
        picker = Gtk.ComboBoxText()
        for token in choices:
            picker.append(token, title_of(token))
        picker.set_active(0)
        for cell in picker.get_cells():
            cell.set_property("ellipsize", Pango.EllipsizeMode.END)
            cell.set_property("max-width-chars", 36)
        named(picker, self.t(source))
        listing.connect("key-press-event", delete_key)
        fill()
        pick = styled(item(None, self.t(source), None, picker, button(self.t(data.TEXT["add"]), add, "primary")),
                      "last")
        holder = empty_card()
        for widget in (listing, separator(), pick):
            holder.pack_start(widget, False, False, 0)
        blocks = [label(self.t(data.TEXT["apps_intro"]), "second"), holder]
        if data.detection_limited():
            blocks.append(label(self.t(data.TEXT["apps_limited"]), "sub"))
        return blocks

    def _open(self, url: str) -> None:
        try:
            Gtk.show_uri_on_window(self.window, url, Gdk.CURRENT_TIME)
        except GLib.Error:
            self.message(url)

    def _link(self, title, subtitle, action, url: str, style: str = "") -> Gtk.EventBox:
        return item(None, self.t(title), self.t(subtitle), button(self.t(action), lambda: self._open(url), style))

    def _system(self) -> list:
        text = data.TEXT
        return [
            card([self.setting(data.APPEARANCE), self.setting(data.LANGUAGE)]),
            card([self._link(text["updates"], text["updates_sub"], text["check"], data.RELEASES_URL, "primary")]),
        ]

    def _about(self) -> list:
        head = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6, margin_top=24)
        head.pack_start(Gtk.Image.new_from_pixbuf(self._app_icon(96)), False, False, 0)
        for text, style in (
            ("EnVi", "title"),
            (f"v{data.VERSION}", "pill"),
            (self.t(data.TEXT["privacy"]), "second"),
        ):
            line = label(text, style, wrap=False)
            line.set_xalign(0.5)
            line.set_halign(Gtk.Align.CENTER)
            head.pack_start(line, False, False, 0)
        text = data.TEXT
        updates = self._link(text["updates"], text["updates_sub"], text["check"], data.RELEASES_URL, "primary")
        report = self._link(text["report"], text["report_sub"], text["report_btn"], data.ISSUES_URL)
        return [head, card([updates, report])]


def run() -> int:
    if not Gtk.init_check(sys.argv)[0]:
        sys.stderr.write("EnVi: không mở được màn hình / cannot open display.\n")
        return 1
    GLib.set_prgname("ev-settings")
    app = SettingsWindow()
    app.window.connect("destroy", lambda _w: Gtk.main_quit())
    app.window.show_all()
    Gtk.main()
    return 0


# ---- Chụp ảnh nghiệm thu (CI chạy dưới xvfb) ----

DEMO = {
    "macros": {"vn": "Việt Nam", "dc": "Số 1 đường Ví Dụ, phường Mẫu", "kg": "Trân trọng kính chào"},
    "bypassApps": ["ung-dung-thu", "trinh-soan-ma"],
}


def _settle(milliseconds: int) -> None:
    loop = GLib.MainLoop()
    GLib.timeout_add(milliseconds, lambda: loop.quit() and False)
    loop.run()


def _colors(pixbuf) -> int:
    """Số màu khác nhau trên lưới điểm mẫu; ảnh trống chỉ có một hai màu."""
    pixels, stride, channels = pixbuf.get_pixels(), pixbuf.get_rowstride(), pixbuf.get_n_channels()
    return len({
        pixels[y * stride + x * channels:y * stride + x * channels + 3]
        for y in range(0, pixbuf.get_height(), 4)
        for x in range(0, pixbuf.get_width(), 4)
    })


def screenshot(folder: pathlib.Path) -> int:
    store = data.Store()
    # Chụp ảnh ghi đè cài đặt: chỉ chạy khi HOME là thư mục tạm còn trống.
    if store.path.exists():
        sys.stderr.write("EnVi: đã có cài đặt ở HOME này, hãy chạy với HOME tạm.\n")
        return 2
    if not Gtk.init_check(sys.argv)[0]:
        sys.stderr.write("EnVi: cần màn hình (xvfb-run).\n")
        return 1
    folder.mkdir(parents=True, exist_ok=True)
    store.update(lambda d: d.update(DEMO))
    app = SettingsWindow(store)
    app.theme.motion = False
    app.window.set_decorated(False)
    app.window.show_all()
    failed, shots = [], {}
    for lang in ("vi", "en"):
        for mode, shade in ((1, "sang"), (2, "toi")):
            app.config = store.update(lambda d: d.update({"uiLanguage": lang, "appearanceMode": mode}))
            app.apply_theme()
            app.build()
            for index, page in enumerate(data.PAGES):
                app.show_page(index)
                app.window.set_focus(None)
                _settle(400)
                name = f"{index + 1}-{page[0]}-{lang}-{shade}.png"
                shot = Gdk.pixbuf_get_from_window(app.window.get_window(), 0, 0, WIDTH, HEIGHT)
                if shot is None or _colors(shot) < 6:
                    failed.append(f"{name}: ảnh trống")
                    continue
                shot.savev(str(folder / name), "png", [], [])
                shots[name] = shot.get_pixels()
                width, height = app.window.get_size()
                if (width, height) != (WIDTH, HEIGHT):
                    failed.append(f"{name}: cửa sổ {width}×{height}, chuẩn {WIDTH}×{HEIGHT}")
    for name, pixels in shots.items():
        if name.endswith("-sang.png") and shots.get(name.replace("-sang.", "-toi.")) == pixels:
            failed.append(f"{name}: Sáng và Tối giống hệt nhau")
    for line in failed:
        print(f"FAIL: {line}")
    print(f"ev-settings: {len(shots)}/20 ảnh trong {folder}")
    return 1 if failed or len(shots) != 20 else 0
