#!/bin/bash
# Builds Lunaris.app (the app, the agent and its menu bar icon) and its zip.
#
#   scripts/packaging/macos/make-app.sh <agent> <helper> <qt-dir> <version> <out-dir> <client> [<server>]
#
# <agent>, <helper>, <client>: lunaris-agent, lunaris-approval-helper and
#   client-desktop built for macOS (FFMPEG_DIR = build-ffmpeg-macos.sh's
#   static FFmpeg).
# <server>: with it a second zip, Lunaris-<version>-Mac-<…>-Full.zip: the same
#   app with the server's program in Contents/Helpers/lunaris-server. It is
#   not installed: "Set up a server here" in the app (This computer) runs its
#   `install` (agent/src/own_server.rs), which makes a server of its own.
# <qt-dir>: the Qt they were built with (its bin/macdeployqt, qml/).
#
# One app for everything: a click on Lunaris opens its window
# (Contents/MacOS/lunaris-client, which lunaris:// links open too). The agent
# runs from the same bundle as a LaunchAgent (turning on sharing in the
# window, or `lunaris-agent --enroll`, sets it up; until then it does not
# run), so macOS shows one "Lunaris" in Privacy & Security. The menu bar icon
# is a hidden app inside it (Contents/Helpers/Lunaris Menu.app,
# dev.lunaris.menu): with an id of its own, or a click on Lunaris would only
# come to the icon that runs. It uses the Qt of the outer app.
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
CLIENT="${6:?client binary}"
SERVER="${7:-}"
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"

APP="$OUT/Lunaris.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$AGENT" "$APP/Contents/MacOS/lunaris-agent"
cp "$CLIENT" "$APP/Contents/MacOS/lunaris-client"
chmod 755 "$APP/Contents/MacOS/"*

sed "s/@VERSION@/$VERSION/g" "$HERE/Info.plist.in" > "$APP/Contents/Info.plist"

# The menu bar icon: an app inside the app. Qt is the outer app's: its
# frameworks (an rpath, set after macdeployqt below), plugins and QML modules
# (qt.conf: its prefix is the outer Contents, three folders up from its own).
MENU="$APP/Contents/Helpers/Lunaris Menu.app"
mkdir -p "$MENU/Contents/MacOS" "$MENU/Contents/Resources"
cp "$HELPER" "$MENU/Contents/MacOS/lunaris-approval-helper"
chmod 755 "$MENU/Contents/MacOS/lunaris-approval-helper"
sed "s/@VERSION@/$VERSION/g" "$HERE/MenuInfo.plist.in" > "$MENU/Contents/Info.plist"
printf '[Paths]\nPrefix = ../../..\nPlugins = PlugIns\nImports = Resources/qml\nQmlImports = Resources/qml\n' \
  > "$MENU/Contents/Resources/qt.conf"
# Where it was to 0.12: the login start and the update of those versions run
# it there (it starts again from its own place, approval-helper/src/main.rs).
ln -s "../Helpers/Lunaris Menu.app/Contents/MacOS/lunaris-approval-helper" "$APP/Contents/MacOS/lunaris-approval-helper"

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
  cp "$APP/Contents/Resources/Lunaris.icns" "$MENU/Contents/Resources/"
fi

# Qt frameworks, plugins and the QML modules both import.
"$QT/bin/macdeployqt" "$APP" -qmldir="$ROOT/client-qml/qml" \
  -executable="$MENU/Contents/MacOS/lunaris-approval-helper" -qmldir="$ROOT/approval-helper/qml" -always-overwrite
# What neither uses (the app plays video and sound: multimedia).
rm -rf "$APP/Contents/PlugIns/sqldrivers" "$APP/Contents/PlugIns/virtualkeyboard" 2>/dev/null || true
# The app finds Qt in the bundle's Frameworks: client-desktop/build.rs links
# it with that rpath (macdeployqt does not add one).
otool -l "$APP/Contents/MacOS/lunaris-client" | grep -q '@executable_path/../Frameworks' \
  || { echo "error: lunaris-client has no @executable_path/../Frameworks rpath (client-desktop/build.rs)" >&2; exit 1; }
# The menu bar icon finds them in the outer app's (approval-helper/build.rs
# links it with @executable_path/../Frameworks, its own bundle's).
install_name_tool -add_rpath "@executable_path/../../../../Frameworks" "$MENU/Contents/MacOS/lunaris-approval-helper"
# Nothing of Qt in its own bundle (macdeployqt may put some there).
rm -rf "$MENU/Contents/Frameworks" "$MENU/Contents/PlugIns"

SIGN="${LUNARIS_MAC_SIGN_IDENTITY:--}"
# Inside out: the frameworks, plugins and the menu bar icon (dev.lunaris.menu,
# its Info.plist's), then the agent under a fixed identifier (what its
# permissions are kept under), then the bundle itself.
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

if [ -n "$SERVER" ]; then
  cp "$SERVER" "$APP/Contents/Helpers/lunaris-server"
  chmod 755 "$APP/Contents/Helpers/lunaris-server"
  # The program, then the bundle again: what is in it already stays signed.
  codesign --force --sign "$SIGN" --timestamp=none --identifier dev.lunaris.server "$APP/Contents/Helpers/lunaris-server"
  codesign --force --sign "$SIGN" --timestamp=none "$APP"
  codesign --verify --deep --strict "$APP"
  case "$ARCHS" in arm64) MAC=AppleSilicon ;; x86_64) MAC=Intel ;; *) MAC=Universal ;; esac
  FULL="$OUT/Lunaris-$VERSION-Mac-$MAC-Full.zip"
  rm -f "$FULL"
  ditto -c -k --keepParent "$APP" "$FULL"
  echo "Built $FULL"
fi
