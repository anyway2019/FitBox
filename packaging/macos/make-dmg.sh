#!/usr/bin/env bash
set -euo pipefail

VERSION="${VERSION:-0.1.1}"
ARCH="${ARCH:-$(uname -m)}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APP="$ROOT/dist/FitBox.app"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$ROOT/target/release/fitbox" "$APP/Contents/MacOS/fitbox"
chmod +x "$APP/Contents/MacOS/fitbox"
sed "s/__VERSION__/$VERSION/g" "$ROOT/packaging/macos/Info.plist.in" > "$APP/Contents/Info.plist"

ICONSET="$ROOT/dist/fitbox.iconset"
rm -rf "$ICONSET"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$ROOT/assets/icons/fitbox-icon.png" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$ROOT/assets/icons/fitbox-icon.png" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/fitbox.icns"

hdiutil create \
  -volname "FitBox $VERSION" \
  -srcfolder "$APP" \
  -ov \
  -format UDZO \
  "$ROOT/dist/FitBox-${VERSION}-macos-${ARCH}.dmg"