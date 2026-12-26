#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Ô chữ GTK thật cho bài gõ thử IBus: ghi nội dung ra tệp mỗi khi đổi để đọc được từ ngoài."""

import sys

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk  # noqa: E402

out, password = sys.argv[1], sys.argv[2] == "password"
win = Gtk.Window(title="ENVI-THU")
entry = Gtk.Entry()
if password:
    entry.set_visibility(False)
    entry.set_input_purpose(Gtk.InputPurpose.PASSWORD)


def save(*_args: object) -> None:
    with open(out, "w", encoding="utf-8") as fh:
        fh.write(entry.get_text())


entry.connect("changed", save)
win.add(entry)
win.connect("destroy", Gtk.main_quit)
win.show_all()
entry.grab_focus()
save()
Gtk.main()
