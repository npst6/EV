#!/usr/bin/env bash
set -euo pipefail

REPO="npst6/EnVi"
ARCH="$(uname -m)"
case "$ARCH" in
    x86_64|amd64) ARCHIVE="EnVi-linux-x86_64.tar.gz" ;;
    aarch64|arm64) ARCHIVE="EnVi-linux-aarch64.tar.gz" ;;
    *)
        echo "ERROR: EnVi Linux prebuilt package targets x86_64 or aarch64 (detected: $ARCH)." >&2
        exit 1
        ;;
esac
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

LATEST_URL="$(curl --proto '=https' --tlsv1.2 -fsSI -o /dev/null -w '%{url_effective}' "https://github.com/${REPO}/releases/latest")"
TAG="${LATEST_URL##*/}"
if ! printf '%s' "$TAG" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+$'; then
    echo "ERROR: Could not resolve latest release tag ($TAG). Aborting safely." >&2
    exit 1
fi
BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"
echo "==> Downloading $ARCHIVE, SHA256SUMS.txt & SHA256SUMS.sig ($TAG)..."
curl --proto '=https' --tlsv1.2 -fsSL "${BASE_URL}/${ARCHIVE}" -o "$TMP_DIR/$ARCHIVE"
curl --proto '=https' --tlsv1.2 -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "$TMP_DIR/SHA256SUMS.txt"
curl --proto '=https' --tlsv1.2 -fsSL "${BASE_URL}/SHA256SUMS.sig" -o "$TMP_DIR/SHA256SUMS.sig"

echo "==> Verifying Ed25519 signature of SHA256SUMS.txt ($TAG)..."
cat > "$TMP_DIR/pub.pem" <<'EOF'
-----BEGIN PUBLIC KEY-----
MCowBQYDK2VwAyEAkRa1mIyGjfmLhz2imlooH/bq85zNZaskyYbvXNTStj4=
-----END PUBLIC KEY-----
EOF
printf 'EnVi %s\n' "$TAG" | cat - "$TMP_DIR/SHA256SUMS.txt" > "$TMP_DIR/msg.bin"
if command -v openssl >/dev/null 2>&1 && openssl pkeyutl -verify -pubin -inkey "$TMP_DIR/pub.pem" -rawin -in "$TMP_DIR/msg.bin" -sigfile "$TMP_DIR/SHA256SUMS.sig" >/dev/null 2>&1; then
    echo "Ed25519 signature OK via openssl ($TAG)"
elif command -v python3 >/dev/null 2>&1; then
    python3 - "$TMP_DIR/SHA256SUMS.txt" "$TMP_DIR/SHA256SUMS.sig" "$TAG" <<'PY'
import hashlib, sys
P = 2**255 - 19
L = 2**252 + 27742317777372353535851937790883648493
D = (-121665 * pow(121666, P - 2, P)) % P
I = pow(2, (P - 1) // 4, P)
PUB = bytes.fromhex("9116b5988c868df98b873da29a5a281ff6eaf39ccd65ab24c986ef5cd4d2b63e")
def add(p, q):
    x1, y1, z1, t1 = p; x2, y2, z2, t2 = q
    a = ((y1 - x1) * (y2 - x2)) % P; b = ((y1 + x1) * (y2 + x2)) % P
    c = (2 * D * t1 * t2) % P; d = (2 * z1 * z2) % P
    e, f, g, h = (b - a) % P, (d - c) % P, (d + c) % P, (b + a) % P
    return ((e * f) % P, (g * h) % P, (f * g) % P, (e * h) % P)
def mul(p, n):
    r = (0, 1, 1, 0)
    while n > 0:
        if n & 1: r = add(r, p)
        p = add(p, p); n >>= 1
    return r
def dec(b):
    y = int.from_bytes(b, "little") & ((1 << 255) - 1)
    if y >= P: raise ValueError("invalid y")
    x2 = ((y * y - 1) * pow((D * y * y + 1) % P, P - 2, P)) % P
    x = pow(x2, (P + 3) // 8, P)
    if (x * x - x2) % P != 0: x = (x * I) % P
    if (x * x - x2) % P != 0: raise ValueError("no root")
    if x == 0 and (b[31] >> 7) == 1: raise ValueError("non-canonical zero")
    if (x & 1) != (b[31] >> 7): x = (-x) % P
    return (x, y, 1, (x * y) % P)
def eq(p, q):
    return (p[0] * q[2] - q[0] * p[2]) % P == 0 and (p[1] * q[2] - q[1] * p[2]) % P == 0
sums = open(sys.argv[1], "rb").read()
sig = open(sys.argv[2], "rb").read()
msg = f"EnVi {sys.argv[3]}\n".encode() + sums
if len(sig) != 64: sys.exit(1)
R, A = dec(sig[:32]), dec(PUB)
S = int.from_bytes(sig[32:], "little")
if S >= L: sys.exit(1)
By = (4 * pow(5, P - 2, P)) % P
Bx = 15112221349535400772501151409588531511454012693041857206046113283949847762202
B = (Bx, By, 1, (Bx * By) % P)
k = int.from_bytes(hashlib.sha512(sig[:32] + PUB + msg).digest(), "little") % L
if not eq(mul(B, S), add(R, mul(A, k))):
    sys.exit(1)
PY
    echo "Ed25519 signature OK ($TAG)"
else
    echo "ERROR: Ed25519 signature verification failed for $TAG. Aborting safely." >&2
    exit 1
fi

echo "==> Verifying SHA-256 checksum..."
EXPECTED_SHA="$(awk -v f="$ARCHIVE" '$2 == f || $2 == "*"f {print $1; exit}' "$TMP_DIR/SHA256SUMS.txt")"
ACTUAL_SHA="$(sha256sum "$TMP_DIR/$ARCHIVE" | awk '{print $1}')"
if [ -z "$EXPECTED_SHA" ] || [ "$EXPECTED_SHA" != "$ACTUAL_SHA" ]; then
    echo "ERROR: SHA-256 verification failed for $ARCHIVE (expected=$EXPECTED_SHA actual=$ACTUAL_SHA). Aborting safely." >&2
    exit 1
fi
echo "SHA-256 OK ($ACTUAL_SHA)"

tar -xzf "$TMP_DIR/$ARCHIVE" -C "$TMP_DIR"
mkdir -p "$HOME/.local/bin" "$HOME/.local/lib" "$HOME/.local/share/metainfo" \
         "$HOME/.local/share/applications" \
         "$HOME/.local/share/icons/hicolor/256x256/apps"

install -m 755 "$TMP_DIR/EnVi-linux/ev-ime-daemon" "$HOME/.local/bin/ev-ime-daemon"
if [ -f "$TMP_DIR/EnVi-linux/ibus-engine-ev" ]; then
    install -m 755 "$TMP_DIR/EnVi-linux/ibus-engine-ev" "$HOME/.local/bin/ibus-engine-ev"
fi
if [ -f "$TMP_DIR/EnVi-linux/ev-settings" ]; then
    install -m 755 "$TMP_DIR/EnVi-linux/ev-settings" "$HOME/.local/bin/ev-settings"
fi
if [ -f "$TMP_DIR/EnVi-linux/ev.png" ]; then
    install -m 644 "$TMP_DIR/EnVi-linux/ev.png" "$HOME/.local/share/icons/hicolor/256x256/apps/ev.png"
fi
if [ -f "$TMP_DIR/EnVi-linux/ev_settings_gtk.py" ]; then
    mkdir -p "$HOME/.local/lib/ev-ime"
    install -m 644 "$TMP_DIR/EnVi-linux/ev_settings_data.py" "$TMP_DIR/EnVi-linux/ev_settings_gtk.py" "$HOME/.local/lib/ev-ime/"
    if [ -f "$TMP_DIR/EnVi-linux/ev_updater.py" ]; then
        install -m 644 "$TMP_DIR/EnVi-linux/ev_updater.py" "$HOME/.local/lib/ev-ime/"
    fi
fi
if ! python3 -c "import gi; gi.require_version('Gtk', '3.0'); from gi.repository import Gtk" >/dev/null 2>&1; then
    echo "CẢNH BÁO: thiếu GTK 3 cho Python nên cửa sổ Cài đặt chưa mở được (bộ gõ vẫn cài)."
    echo "  Debian, Ubuntu: sudo apt install python3-gi gir1.2-gtk-3.0"
    echo "  Fedora: sudo dnf install python3-gobject gtk3 · Arch: sudo pacman -S python-gobject gtk3"
fi
install -m 644 "$TMP_DIR/EnVi-linux/libadapter_linux.so" "$HOME/.local/lib/libadapter_linux.so"
install -m 644 "$TMP_DIR/EnVi-linux/io.github.npst6.EV.metainfo.xml" "$HOME/.local/share/metainfo/io.github.npst6.EV.metainfo.xml"
if [ -f "$TMP_DIR/EnVi-linux/ev.desktop" ]; then
    # Ghi đường dẫn tuyệt đối tới ~/.local/bin/ev-settings để bấm từ app launcher hoạt động ngay cả khi ~/.local/bin chưa vào PATH GUI.
    sed "s|^Exec=ev-settings|Exec=$HOME/.local/bin/ev-settings|" \
        "$TMP_DIR/EnVi-linux/ev.desktop" > "$HOME/.local/share/applications/ev.desktop"
    chmod 644 "$HOME/.local/share/applications/ev.desktop"
fi

# IBus tự chạy bộ gõ. Bản cũ đặt cả cửa sổ Cài đặt vào mục tự khởi động nên nó bật lên mỗi lần đăng nhập.
rm -f "$HOME/.config/autostart/ev.desktop"

if [ -f "$TMP_DIR/EnVi-linux/ev.xml" ]; then
    mkdir -p "$HOME/.local/share/ibus/component"
    sed "s|/usr/libexec/ibus-engine-ev|$HOME/.local/bin/ibus-engine-ev|g; s|/usr/share/icons/hicolor/256x256/apps/ev.png|$HOME/.local/share/icons/hicolor/256x256/apps/ev.png|g" \
        "$TMP_DIR/EnVi-linux/ev.xml" > "$HOME/.local/share/ibus/component/ev.xml"
fi

# Clean up any legacy stdin-EOF systemd service (ev-ime-daemon is spawned on demand by ibus-engine-ev)
if command -v systemctl >/dev/null 2>&1; then
    systemctl --user disable --now ev-ime.service 2>/dev/null || true
fi
rm -f "$HOME/.config/systemd/user/ev-ime.service" 2>/dev/null || true

if command -v ibus >/dev/null 2>&1; then
    ibus write-cache 2>/dev/null || true
    ibus restart 2>/dev/null || true
    sleep 1
    ibus engine ev-telex 2>/dev/null || true
fi
if [ -d "$TMP_DIR/EnVi-linux/fcitx5" ] && command -v fcitx5 >/dev/null 2>&1; then
    mkdir -p "$HOME/.local/share/fcitx5/inputmethod" "$HOME/.local/share/fcitx5/addon"
    install -m 644 "$TMP_DIR/EnVi-linux/fcitx5/envi.conf" "$HOME/.local/share/fcitx5/inputmethod/envi.conf"
    install -m 644 "$TMP_DIR/EnVi-linux/fcitx5/envi-addon.conf" "$HOME/.local/share/fcitx5/addon/envi.conf"
fi
# Auto-activate `ev-telex` input source on GNOME desktops so user needs zero manual Settings clicks
if command -v gsettings >/dev/null 2>&1; then
    CUR_SOURCES="$(gsettings get org.gnome.desktop.input-sources sources 2>/dev/null || true)"
    if [ -n "$CUR_SOURCES" ] && ! echo "$CUR_SOURCES" | grep -q "ev-telex"; then
        # Tránh tạo cú pháp GVariant lỗi `[, ('ibus', 'ev-telex')]` khi danh sách nguồn nhập đang rỗng.
        if echo "$CUR_SOURCES" | grep -q '\[\]'; then
            NEW_SOURCES="[('ibus', 'ev-telex')]"
        else
            NEW_SOURCES="$(echo "$CUR_SOURCES" | sed "s/]$/, ('ibus', 'ev-telex')]/")"
        fi
        gsettings set org.gnome.desktop.input-sources sources "$NEW_SOURCES" 2>/dev/null || true
    fi
fi

echo ""
echo "Installed EnVi -> $HOME/.local/bin/ev-ime-daemon + ibus-engine-ev (IBus component registered)."
