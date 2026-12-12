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

hdiutil create \
  -volname "FitBox $VERSION" \
  -srcfolder "$APP" \
  -ov \
  -format UDZO \
  "$ROOT/dist/FitBox-${VERSION}-macos-${ARCH}.dmg"