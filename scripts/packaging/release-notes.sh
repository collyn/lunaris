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

# first <glob>: the name of the first file matching it, or nothing.
first() {
  local f
  for f in "$dir"/$1; do
    [ -f "$f" ] && { basename "$f"; return 0; }
  done
  return 0
}

row() { printf '| %s |' "$1"; shift; local c; for c in "$@"; do printf ' %s |' "$c"; done; printf '\n'; }

# app_table <package> <windows installer> <windows zip> <AppImage> <macOS zip prefix>:
# the agent's or the app's table. Fedora and Arch get a column only when
# their package was built.
app_table() {
  local pkg="$1" exe="$2" zip="$3" appimage="$4" mac="$5"
  local rpm arch
  rpm="$(first "$pkg-[0-9]*.x86_64.rpm")"
  arch="$(first "$pkg-[0-9]*-x86_64.pkg.tar.zst")"
  local head="| | Windows | Ubuntu / Debian |" line="|---|---|---|"
  [ -n "$rpm" ] && { head="$head Fedora |"; line="$line---|"; }
  [ -n "$arch" ] && { head="$head Arch Linux |"; line="$line---|"; }
  printf '%s Linux (any) | macOS |\n%s---|---|\n' "$head" "$line"
  local x86=("$(cell "$(link Installer "$exe")" "$(link ZIP "$zip")")" "$(link .deb "${pkg}_${version}_amd64.deb")")
  local arm=("" "")
  [ -n "$rpm" ] && { x86+=("$(link .rpm "$rpm")"); arm+=(""); }
  [ -n "$arch" ] && { x86+=("$(link package "$arch")"); arm+=(""); }
  x86+=("$(link AppImage "$appimage")" "$(link Intel "$mac-${version}-macos-x86_64.zip")")
  arm+=("" "$(link "Apple silicon" "$mac-${version}-macos-arm64.zip")")
  row "x86-64 (64-bit)" "${x86[@]}"
  row "ARM64" "${arm[@]}"
}

cat <<EOF
## Download

**New here?** Install the **server** on one computer that stays on, open its
page in a browser, then press **Add computer** there: it gives each computer
the right agent, so you do not need the agent files below.

### Server

| | Windows | Ubuntu / Debian | Linux (any) | macOS |
|---|---|---|---|---|
EOF
row "x86-64 (64-bit)" \
  "$(cell "$(link Installer lunaris-server-installer-windows.exe)" "$(link ZIP lunaris-server-windows-x86_64.zip)")" \
  "$(link .deb "lunaris-server_${version}_amd64.deb")" \
  "$(link tar.gz lunaris-server-linux-x86_64.tar.gz)" \
  "$(link Intel lunaris-server-macos-x86_64.tar.gz)"
row "ARM64" "" \
  "$(link .deb "lunaris-server_${version}_arm64.deb")" \
  "$(link tar.gz lunaris-server-linux-aarch64.tar.gz)" \
  "$(link "Apple silicon" lunaris-server-macos-arm64.tar.gz)"

cat <<EOF

Ubuntu or Debian, in a terminal:

\`\`\`bash
wget -O /tmp/lunaris-server.deb "$base/lunaris-server_${version}_\$(dpkg --print-architecture).deb"
sudo apt install -y /tmp/lunaris-server.deb
sudo cat /var/lib/lunaris/setup_code.txt
\`\`\`

Synology NAS (DSM 7): $(link "the package" "lunaris-server-${version}-synology.spk") for Package Center, or the package source \`https://$owner.github.io/${repo#*/}/index.json\`: [Synology](https://github.com/$repo/blob/main/docs/synology.md).
Docker (amd64, arm64): \`docker pull ghcr.io/$owner/lunaris-server:${version}\`.
Other ways: [Installing the server](https://github.com/$repo/blob/main/docs/server.md).
Already on 0.9.9 or newer: **Administration → Server → Update now** on the Lunaris page.

### Lunaris app (the viewer, and the agent of a computer you control)

One download for both. The web page is all you need to connect: the viewer
is optional (**Open in the Lunaris app** on a computer's card, lowest delay,
for games). The agent shares a computer once it is added to a server (**Add
computer** on the server's page); on a computer that only views others
nothing of it runs.

EOF
app_table lunaris-agent lunaris-agent-installer-windows.exe lunaris-agent-windows.zip lunaris-agent-linux-x86_64.AppImage Lunaris

cat <<EOF

### Checking a download

\`SHA256SUMS\` lists every file's checksum and \`SHA256SUMS.sig\` signs it; the
server and the agents check both before they install an update. Which commit
built a file: \`gh attestation verify <file> --repo $repo\`.
EOF
