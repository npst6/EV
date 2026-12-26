#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Gõ phím thật qua phiên IBus (ibus-daemon + bộ gõ đã cài) vào ô chữ GTK rồi đọc lại chữ hiện ra.
# Cần gói .deb đã cài và: xvfb xdotool openbox dbus-x11 ibus ibus-gtk3 python3-gi gir1.2-gtk-3.0
#   xvfb-run -a dbus-run-session -- bash scripts/dev/test-linux-ibus.sh
# Gõ ở cả nhịp người (120 ms) lẫn gõ dồn (30 ms, 5 ms) để chặn lỗi dấu cách sau dấu phẩy nhảy chỗ.
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
export GTK_IM_MODULE=ibus XMODIFIERS=@im=ibus
openbox >/dev/null 2>&1 &
ibus-daemon -drx --panel=disable
for _ in $(seq 50); do ibus list-engine 2>/dev/null | grep -q ev-telex && break; sleep 0.2; done
ibus engine ev-telex || { echo "Không chọn được bộ gõ ev-telex"; exit 1; }
FAILED=0

run_case() { # tên, kiểu ô (text|password), nhịp ms, chữ mong đợi, các bước gõ (chuỗi, hoặc key:Tên)
    local name="$1" kind="$2" delay="$3" want="$4"; shift 4
    local out app wid step got
    out="$(mktemp)"
    /usr/bin/python3 "$HERE/test-linux-ibus-entry.py" "$out" "$kind" 2>/dev/null &
    app=$!
    wid="$(timeout 10 xdotool search --sync --name '^ENVI-THU$' | head -1)"
    xdotool windowactivate --sync "$wid"
    # Không gọi `ibus engine` ở đây: đổi bộ gõ lúc ô đang nhận phím làm rơi và lặp phím.
    sleep 1
    for step in "$@"; do
        case "$step" in
            key:*) xdotool key --delay "$delay" "${step#key:}" ;;
            *) xdotool type --delay "$delay" -- "$step" ;;
        esac
        sleep 0.3
    done
    sleep 0.7
    got="$(cat "$out")"
    if [ "$got" = "$want" ]; then
        echo "DAT  $name"
    else
        echo "HONG $name: muốn '$want', ra '$got'"
        FAILED=1
    fi
    kill "$app" 2>/dev/null
    wait "$app" 2>/dev/null
    rm -f "$out"
}

run_case "cau-mau" text 120 "tiếng việt " "tieengs vieetj "
run_case "cau-dai" text 120 "đây là bộ gõ tiếng Việt, chào bạn. " "ddaay laf booj gox tieengs Vieetj, chaof banj. "
run_case "cau-dai-30ms" text 30 "đây là bộ gõ tiếng Việt, chào bạn. " "ddaay laf booj gox tieengs Vieetj, chaof banj. "
run_case "cau-dai-5ms" text 5 "đây là bộ gõ tiếng Việt, chào bạn. " "ddaay laf booj gox tieengs Vieetj, chaof banj. "
run_case "enter" text 120 "xin chào" "xin chaof" key:Return
run_case "xoa-lui" text 120 "tiếng " "tieengs" key:BackSpace "s "
# Hồi quy 26/12/2026: xóa dấu cách rồi gõ dấu thì mất cả chữ vừa gõ.
run_case "sua-tu-cu" text 120 "toán" "toan " key:BackSpace "s" key:Return
run_case "mat-khau" password 120 "tieengs vieetj " "tieengs vieetj "
exit "$FAILED"
