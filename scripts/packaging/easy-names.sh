#!/usr/bin/env bash
# Copies the release files a person downloads under names that say what they
# are for. The first names stay: updates and the server's install scripts
# take the files by them (agent/src/self_update.rs, server/src/self_update.rs,
# server/src/install.rs).
#
#   Lunaris-<v>-<system>-Full…     the app, the agent and a server to set up
#   Lunaris-<v>-<system>…          the app and the agent
#   Lunaris-Server-<v>-<system>…   the server alone
#
# (The full files of Linux and the Mac are built under these names:
# linux/make-full.sh, macos/make-app.sh.)
#
#   easy-names.sh <version> <folder with the release files>
set -euo pipefail
v="$1"
cd "$2"

# name <file> <easy name>: only for a file that was built.
name() {
  [ -f "$1" ] || { echo "easy-names: no $1" >&2; return 0; }
  # A link where possible: the same bytes, no more space on the disk.
  ln -f "$1" "$2" 2>/dev/null || cp "$1" "$2"
}

name lunaris-agent-installer-windows.exe "Lunaris-$v-Windows-Full-Setup.exe"
name lunaris-agent-windows.zip "Lunaris-$v-Windows.zip"
name "lunaris-agent_${v}_amd64.deb" "Lunaris-$v-Ubuntu-Debian.deb"
for f in lunaris-agent-"$v"-*.x86_64.rpm; do name "$f" "Lunaris-$v-Fedora.rpm"; done
for f in lunaris-agent-"$v"-*-x86_64.pkg.tar.zst; do name "$f" "Lunaris-$v-Arch.pkg.tar.zst"; done
name lunaris-agent-linux-x86_64.AppImage "Lunaris-$v-Linux.AppImage"
name "Lunaris-$v-macos-arm64.zip" "Lunaris-$v-Mac-AppleSilicon.zip"
name "Lunaris-$v-macos-x86_64.zip" "Lunaris-$v-Mac-Intel.zip"

name lunaris-server-installer-windows.exe "Lunaris-Server-$v-Windows-Setup.exe"
name "lunaris-server_${v}_amd64.deb" "Lunaris-Server-$v-Ubuntu-Debian.deb"
name "lunaris-server_${v}_arm64.deb" "Lunaris-Server-$v-Ubuntu-Debian-ARM64.deb"
# (lunaris-server-<v>-synology.spk says what it is already, and a second name
# that differs only in capitals is the same name to GitHub.)

# GitHub takes two names that differ only in capitals for one file and fails
# the upload after everything is built and signed: stop here instead.
twice="$(find . -maxdepth 1 -type f -printf '%f\n' | tr '[:upper:]' '[:lower:]' | LC_ALL=C sort | uniq -d)"
if [ -n "$twice" ]; then
  echo "easy-names: names that differ only in capitals: $twice" >&2
  exit 1
fi
