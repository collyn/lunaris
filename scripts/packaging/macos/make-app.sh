#!/bin/bash
# Builds Lunaris.app (the macOS agent) and its zip.
#
#   scripts/packaging/macos/make-app.sh <agent> <helper> <qt-dir> <version> <out-dir>
#
# <agent>, <helper>: lunaris-agent and lunaris-approval-helper built for
#   macOS (FFMPEG_DIR = build-ffmpeg-macos.sh's static FFmpeg).
# <qt-dir>: the Qt used for the helper (its bin/macdeployqt, qml/).
#
# The app opens the menu bar helper; the agent runs from the same bundle as
# a LaunchAgent (`lunaris-agent --enroll` sets it up). Both are inside one
# bundle so macOS shows one "Lunaris" in Privacy & Security.
#
# Signing: with LUNARIS_MAC_SIGN_IDENTITY (a code signing identity in the
# keychain, e.g. the project's self-signed "Lunaris Code Signing"), every
# release is signed by the same certificate, so the permissions the person
# gave (Screen Recording, Accessibility) stay through updates: macOS keys them
# to the identifier and that certificate. Without it, ad hoc (Apple Silicon
# runs nothing unsigned) and each build is a new program to macOS. Gatekeeper
# warns at the first open either way (not notarized: no Developer ID).
set -euo pipefail
# Qt tools want a UTF-8 locale (else macdeployqt mixes a warning into its QML scan).
export LC_ALL=en_US.UTF-8

AGENT="${1:?agent binary}"
HELPER="${2:?helper binary}"
QT="${3:?Qt dir}"
VERSION="${4:?version}"
OUT="${5:?out dir}"
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"

APP="$OUT/Lunaris.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$AGENT" "$APP/Contents/MacOS/lunaris-agent"
cp "$HELPER" "$APP/Contents/MacOS/lunaris-approval-helper"
chmod 755 "$APP/Contents/MacOS/"*

sed "s/@VERSION@/$VERSION/g" "$HERE/Info.plist.in" > "$APP/Contents/Info.plist"

# The app icon, from the master artwork.
if command -v rsvg-convert >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
  set_dir="$OUT/lunaris.iconset"
  rm -rf "$set_dir"; mkdir -p "$set_dir"
  for s in 16 32 128 256 512; do
    rsvg-convert -w $s -h $s "$ROOT/web/public/favicon.svg" -o "$set_dir/icon_${s}x${s}.png"
    rsvg-convert -w $((s*2)) -h $((s*2)) "$ROOT/web/public/favicon.svg" -o "$set_dir/icon_${s}x${s}@2x.png"
  done
  iconutil -c icns "$set_dir" -o "$APP/Contents/Resources/Lunaris.icns"
  rm -rf "$set_dir"
fi

# Qt frameworks, plugins and the QML modules the helper imports.
"$QT/bin/macdeployqt" "$APP" \
  -executable="$APP/Contents/MacOS/lunaris-approval-helper" \
  -qmldir="$ROOT/approval-helper/qml" \
  -always-overwrite
# What a menu bar helper does not use.
rm -rf "$APP/Contents/PlugIns/sqldrivers" "$APP/Contents/PlugIns/virtualkeyboard" \
       "$APP/Contents/PlugIns/multimedia" "$APP/Contents/PlugIns/networkinformation" 2>/dev/null || true
# The helper finds Qt in the bundle's Frameworks: approval-helper/build.rs
# links it with that rpath (macdeployqt does not add one).
otool -l "$APP/Contents/MacOS/lunaris-approval-helper" | grep -q '@executable_path/../Frameworks' \
  || { echo "error: lunaris-approval-helper has no @executable_path/../Frameworks rpath (approval-helper/build.rs)" >&2; exit 1; }

SIGN="${LUNARIS_MAC_SIGN_IDENTITY:--}"
# Inside out: the frameworks and plugins, then the agent under a fixed
# identifier (what its permissions are kept under), then the bundle itself.
codesign --force --deep --sign "$SIGN" --timestamp=none "$APP"
codesign --force --sign "$SIGN" --timestamp=none --identifier dev.lunaris.agent.daemon \
  "$APP/Contents/MacOS/lunaris-agent"
codesign --force --sign "$SIGN" --timestamp=none "$APP"
codesign --verify --deep --strict "$APP"
codesign -d -r- "$APP/Contents/MacOS/lunaris-agent" 2>&1 | grep designated || true

ARCHS="$(lipo -archs "$APP/Contents/MacOS/lunaris-agent" | tr ' ' '-')"
ZIP="$OUT/Lunaris-$VERSION-macos-$ARCHS.zip"
rm -f "$ZIP"
ditto -c -k --keepParent "$APP" "$ZIP"
echo "Built $APP and $ZIP"
