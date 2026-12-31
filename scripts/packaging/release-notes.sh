#!/usr/bin/env bash
# Writes the release page text: a table of downloads for each system.
#   release-notes.sh <tag> <folder with the release files>  > notes.md
# A link is shown only for a file that is in the folder, so a package that
# was not built leaves its cell empty.
set -euo pipefail

tag="$1"
dir="$2"
version="${tag#v}"
repo="${GITHUB_REPOSITORY:-collyn/lunaris}"
owner="${repo%%/*}"
base="https://github.com/$repo/releases/download/$tag"

# link <text> <file>: a markdown link if the file is there, else nothing.
link() {
  [ -f "$dir/$2" ] && printf '[%s](%s/%s)' "$1" "$base" "$2"
  return 0
}

# cell <link>...: the links that exist, joined by " · ".
cell() {
  local out="" l
  for l in "$@"; do
    [ -n "$l" ] || continue
    out="${out:+$out · }$l"
  done
  printf '%s' "$out"
}

row() { printf '| %s |' "$1"; shift; local c; for c in "$@"; do printf ' %s |' "$c"; done; printf '\n'; }

cat <<EOF
## Download

**Everything in one file**: the app (connect to computers), the agent (share
this computer) and a server of your own, which is set up only if you ask for it.

| Your computer | Download |
|---|---|
EOF
row "Windows 10, 11" "$(link "Lunaris-$version-Windows-Full-Setup.exe" "Lunaris-$version-Windows-Full-Setup.exe")"
row "Mac with Apple silicon (M1 and newer)" "$(link "Lunaris-$version-Mac-AppleSilicon-Full.zip" "Lunaris-$version-Mac-AppleSilicon-Full.zip")"
row "Mac with an Intel processor" "$(link "Lunaris-$version-Mac-Intel-Full.zip" "Lunaris-$version-Mac-Intel-Full.zip")"
row "Ubuntu 24.04+, Debian 13+" "$(link "Lunaris-$version-Ubuntu-Debian-Full.deb" "Lunaris-$version-Ubuntu-Debian-Full.deb")"
row "Fedora" "$(link "Lunaris-$version-Fedora-Full.rpm" "Lunaris-$version-Fedora-Full.rpm")"
row "Arch Linux" "$(link "Lunaris-$version-Arch-Full.pkg.tar.zst" "Lunaris-$version-Arch-Full.pkg.tar.zst")"

cat <<EOF

A server is only needed to manage several computers and accounts yourself.
Windows asks for it while installing; on Linux and the Mac open Lunaris →
**This computer** → **Set up a server here**.

### Without the server

The app and the agent alone, for a computer that only connects or is shared.

| | |
|---|---|
EOF
row "Windows, no installer" "$(link "Lunaris-$version-Windows.zip" "Lunaris-$version-Windows.zip")"
row "Mac" "$(cell "$(link "Apple silicon" "Lunaris-$version-Mac-AppleSilicon.zip")" "$(link Intel "Lunaris-$version-Mac-Intel.zip")")"
row "Linux" "$(cell "$(link "Ubuntu / Debian" "Lunaris-$version-Ubuntu-Debian.deb")" "$(link Fedora "Lunaris-$version-Fedora.rpm")" "$(link "Arch Linux" "Lunaris-$version-Arch.pkg.tar.zst")" "$(link "any other (AppImage)" "Lunaris-$version-Linux.AppImage")")"

cat <<EOF

### The server alone

For a computer that stays on. Open its page in a browser, then press **Add
computer** there: it gives each computer the right file.

| | |
|---|---|
EOF
row "Windows" "$(cell "$(link Installer "Lunaris-Server-$version-Windows-Setup.exe")" "$(link ZIP lunaris-server-windows-x86_64.zip)")"
row "Ubuntu / Debian" "$(cell "$(link x86-64 "Lunaris-Server-$version-Ubuntu-Debian.deb")" "$(link ARM64 "Lunaris-Server-$version-Ubuntu-Debian-ARM64.deb")")"
row "Any other Linux" "$(cell "$(link x86-64 lunaris-server-linux-x86_64.tar.gz)" "$(link ARM64 lunaris-server-linux-aarch64.tar.gz)")"
row "Mac" "$(cell "$(link "Apple silicon" lunaris-server-macos-arm64.tar.gz)" "$(link Intel lunaris-server-macos-x86_64.tar.gz)")"
row "Synology NAS (DSM 7)" "$(cell "$(link "Package" "Lunaris-Server-$version-Synology.spk")" "or the package source \`https://lunadesk.net/synology/index.json\` ([how](https://github.com/$repo/blob/main/docs/synology.md))")"
row "Docker (amd64, arm64)" "\`docker pull ghcr.io/$owner/lunaris-server:${version}\`"

cat <<EOF

On Ubuntu or Debian its page asks for a one-time code: \`sudo cat /var/lib/lunaris/setup_code.txt\`.
Other ways: [Installing the server](https://github.com/$repo/blob/main/docs/server.md).
Already on 0.9.9 or newer: **Administration → Server → Update now** on the Lunaris page.

### Checking a download

Files named \`lunaris-…\` in the list below are the same ones under the names
that updates use. \`SHA256SUMS\` lists every file's checksum and
\`SHA256SUMS.sig\` signs it; the server and the agents check both before they
install an update. Which commit built a file:
\`gh attestation verify <file> --repo $repo\`.
EOF
