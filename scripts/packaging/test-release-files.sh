#!/usr/bin/env bash
# Tries what only a tag's run does with the finished files, on empty stand-ins:
# the easy names, one line per content for the attestation, and a release page
# whose links all lead to a file. Run by CI on every push.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
v=9.8.7
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
mkdir "$dir/files"
for f in lunaris-server-linux-{x86_64,aarch64}.tar.gz lunaris-server_${v}_{amd64,arm64}.deb \
  lunaris-server-$v-synology.spk synology-catalog.json \
  lunaris-agent_${v}_amd64.deb lunaris-agent-$v-1.fc44.x86_64.rpm lunaris-agent-$v-1-x86_64.pkg.tar.zst \
  Lunaris-$v-{Ubuntu-Debian-Full.deb,Fedora-Full.rpm,Arch-Full.pkg.tar.zst} \
  lunaris-agent-linux-x86_64.AppImage \
  lunaris-server-windows-x86_64.zip lunaris-server-installer-windows.exe \
  lunaris-agent-windows.zip lunaris-agent-installer-windows.exe \
  Lunaris-$v-macos-{arm64,x86_64}.zip Lunaris-$v-Mac-{AppleSilicon,Intel}-Full.zip \
  lunaris-server-macos-{arm64,x86_64}.tar.gz; do
  echo "$f" > "$dir/files/$f"
done

"$here/easy-names.sh" "$v" "$dir/files" 2> "$dir/said"
if [ -s "$dir/said" ]; then cat "$dir/said" >&2; exit 1; fi

"$here/release-notes.sh" "v$v" "$dir/files" > "$dir/notes.md"
links=0
for f in $(grep -oE "releases/download/v$v/[^)]+" "$dir/notes.md" | sed 's|.*/||'); do
  [ -f "$dir/files/$f" ] || { echo "the release page links to $f, which is not there" >&2; exit 1; }
  links=$((links + 1))
done
# An empty cell means a file the page looks for under another name.
if grep -nE '\| +\|$' "$dir/notes.md" | grep -vE '^[0-9]+:\| \| \|$'; then
  echo "a row of the release page has no download" >&2; exit 1
fi
grep -q "lunaris-server-$v-synology.spk" "$dir/notes.md" || { echo "no Synology package on the release page" >&2; exit 1; }

# The guard itself: a name that differs only in capitals must stop it.
cp "$dir/files/lunaris-server-$v-synology.spk" "$dir/files/Lunaris-Server-$v-Synology.spk"
if "$here/easy-names.sh" "$v" "$dir/files" 2>/dev/null; then
  echo "easy-names.sh let two names through that differ only in capitals" >&2; exit 1
fi
echo "release files: $links links, all there; no name twice"
