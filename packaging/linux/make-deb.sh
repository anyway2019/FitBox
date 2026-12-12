#!/usr/bin/env bash
set -euo pipefail

VERSION="${VERSION:-0.1.2}"
ARCH="${ARCH:-amd64}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
PKG="$ROOT/dist/FitBox_${VERSION}_${ARCH}"

rm -rf "$PKG"
mkdir -p "$PKG/DEBIAN" "$PKG/usr/bin" "$PKG/usr/share/applications" "$PKG/usr/share/icons/hicolor/256x256/apps"
cp "$ROOT/target/release/fitbox" "$PKG/usr/bin/fitbox"
chmod +x "$PKG/usr/bin/fitbox"
cp "$ROOT/packaging/linux/fitbox.desktop" "$PKG/usr/share/applications/fitbox.desktop"
cp "$ROOT/assets/icons/fitbox-icon.png" "$PKG/usr/share/icons/hicolor/256x256/apps/fitbox.png"

cat > "$PKG/DEBIAN/control" <<EOF
Package: fitbox
Version: $VERSION
Section: utils
Priority: optional
Architecture: $ARCH
Maintainer: FitBox Contributors <noreply@github.com>
Depends: libc6, libxkbcommon0, libwayland-client0, libx11-6, libxcb1, libvulkan1
Description: Native FIT activity analysis and visualization desktop app
EOF

dpkg-deb --build "$PKG" "$ROOT/dist/FitBox_${VERSION}_${ARCH}.deb"
tar -czf "$ROOT/dist/FitBox-${VERSION}-linux-x86_64.tar.gz" -C "$ROOT/target/release" fitbox