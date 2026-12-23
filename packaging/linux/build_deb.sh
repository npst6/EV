#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="0.2.0"
ARCH="amd64"
PKG_DIR="$ROOT_DIR/dist/deb-staging"
DEB_OUT="$ROOT_DIR/dist/ev-ime_${VERSION}_${ARCH}.deb"

rm -rf "$PKG_DIR"
mkdir -p "$PKG_DIR/DEBIAN" \
         "$PKG_DIR/usr/bin" \
         "$PKG_DIR/usr/lib" \
         "$PKG_DIR/usr/libexec" \
         "$PKG_DIR/usr/share/ibus/component" \
         "$PKG_DIR/usr/share/metainfo"

cat > "$PKG_DIR/DEBIAN/control" <<EOF
Package: ev-ime
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Maintainer: Nguyen Phuc Son Tung <npst66@gmail.com>
Homepage: https://npst6.github.io/EV/
Description: EV — 100% offline Vietnamese Input Method Engine written in Rust
 Zero-dependency core, Snapshot Undo, Smart Restore, and focus_epoch guard.
EOF

install -m 755 "$ROOT_DIR/target/release/ev-ime-daemon" "$PKG_DIR/usr/bin/ev-ime-daemon"
install -m 644 "$ROOT_DIR/target/release/libadapter_linux.so" "$PKG_DIR/usr/lib/libadapter_linux.so"
install -m 755 "$ROOT_DIR/packaging/linux/ibus-engine-ev" "$PKG_DIR/usr/libexec/ibus-engine-ev"
install -m 644 "$ROOT_DIR/packaging/linux/ev.xml" "$PKG_DIR/usr/share/ibus/component/ev.xml"
install -m 644 "$ROOT_DIR/packaging/linux/io.github.npst6.EV.metainfo.xml" "$PKG_DIR/usr/share/metainfo/io.github.npst6.EV.metainfo.xml"

dpkg-deb --build --root-owner-group "$PKG_DIR" "$DEB_OUT"
echo "SUCCESS: Built $DEB_OUT"
