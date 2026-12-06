#!/bin/bash
# Builds "Lunaris Client.app" (the stream window that lunaris:// links open)
# and its zip.
#
#   scripts/packaging/macos/make-client-app.sh <client> <qt-dir> <version> <out-dir>
#
# <client>: client-desktop built for macOS (FFMPEG_DIR = build-ffmpeg-macos.sh's
#   static FFmpeg).
# <qt-dir>: the Qt it was built with (its bin/macdeployqt, qml/).
#
# Signing: as make-app.sh (LUNARIS_MAC_SIGN_IDENTITY, else ad hoc). The client
# asks macOS for no permission that is kept per signature, except the
# microphone when a session turns it on.
set -euo pipefail
# Qt tools want a UTF-8 locale (else macdeployqt mixes a warning into its QML scan).
export LC_ALL=en_US.UTF-8

CLIENT="${1:?client binary}"
QT="${2:?Qt dir}"
VERSION="${3:?version}"
OUT="${4:?out dir}"
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"

APP="$OUT/Lunaris Client.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$CLIENT" "$APP/Contents/MacOS/lunaris-client"
chmod 755 "$APP/Contents/MacOS/lunaris-client"

sed "s/@VERSION@/$VERSION/g" "$HERE/ClientInfo.plist.in" > "$APP/Contents/Info.plist"

# The app icon, from the master artwork.
if command -v rsvg-convert >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
  set_dir="$OUT/lunaris-client.iconset"
  rm -rf "$set_dir"; mkdir -p "$set_dir"
  for s in 16 32 128 256 512; do
    rsvg-convert -w $s -h $s "$ROOT/web/public/favicon.svg" -o "$set_dir/icon_${s}x${s}.png"
    rsvg-convert -w $((s*2)) -h $((s*2)) "$ROOT/web/public/favicon.svg" -o "$set_dir/icon_${s}x${s}@2x.png"
  done
  iconutil -c icns "$set_dir" -o "$APP/Contents/Resources/Lunaris.icns"
  rm -rf "$set_dir"
fi

# Qt frameworks, plugins and the QML modules the client imports.
"$QT/bin/macdeployqt" "$APP" \
  -executable="$APP/Contents/MacOS/lunaris-client" \
  -qmldir="$ROOT/client-qml/qml" \
  -always-overwrite
# What a stream window does not use.
rm -rf "$APP/Contents/PlugIns/sqldrivers" "$APP/Contents/PlugIns/virtualkeyboard" 2>/dev/null || true
# The client finds Qt in the bundle's Frameworks: client-desktop/build.rs
# links it with that rpath (macdeployqt does not add one).
otool -l "$APP/Contents/MacOS/lunaris-client" | grep -q '@executable_path/../Frameworks' \
  || { echo "error: lunaris-client has no @executable_path/../Frameworks rpath (client-desktop/build.rs)" >&2; exit 1; }

SIGN="${LUNARIS_MAC_SIGN_IDENTITY:--}"
codesign --force --deep --sign "$SIGN" --timestamp=none "$APP"
codesign --verify --deep --strict "$APP"

ARCHS="$(lipo -archs "$APP/Contents/MacOS/lunaris-client" | tr ' ' '-')"
ZIP="$OUT/Lunaris-Client-$VERSION-macos-$ARCHS.zip"
rm -f "$ZIP"
ditto -c -k --keepParent "$APP" "$ZIP"
echo "Built $APP and $ZIP"
