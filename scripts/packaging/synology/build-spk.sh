#!/bin/sh
# The Synology package of the server (DSM 7, Package Center):
#   scripts/packaging/synology/build-spk.sh <version> <x86_64 binary> <aarch64 binary> <output folder>
# makes <output folder>/lunaris-server-<version>-synology.spk.
#
# One package for every 64-bit Synology ("noarch"): it carries the static
# binaries of both processors (release.yml's build-server-linux) and
# start-stop-status runs the one of the NAS. A static package source (the
# catalog of make-catalog.py on GitHub Pages) cannot pick a file by
# processor, so one file it is.
#
# Needs: tar, gzip, md5sum, rsvg-convert (librsvg2-bin).
set -eu

version="${1:?version}"
x86="${2:?x86_64 binary}"
arm="${3:?aarch64 binary}"
out="${4:?output folder}"

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"

# The program and the menu's link (package.tgz, unpacked into the package's
# target folder).
pkg="$work/package"
mkdir -p "$pkg/bin" "$pkg/app/images"
install -m 755 "$x86" "$pkg/bin/lunaris-server-x86_64"
install -m 755 "$arm" "$pkg/bin/lunaris-server-aarch64"
cp "$here/app/config" "$here/app/lunaris-server.sc" "$pkg/app/"
for size in 16 24 32 48 64 72 256; do
    rsvg-convert -w "$size" -h "$size" "$root/assets/brand/lunaris.svg" -o "$pkg/app/images/lunaris_$size.png"
done
cp "$root/LICENSE" "$pkg/LICENSE"
tar -C "$pkg" --owner=0 --group=0 -czf "$work/package.tgz" .

spk="$work/spk"
mkdir -p "$spk"
mv "$work/package.tgz" "$spk/"
cp -R "$here/scripts" "$here/conf" "$here/WIZARD_UIFILES" "$spk/"
chmod 755 "$spk"/scripts/*
rsvg-convert -w 64 -h 64 "$root/assets/brand/lunaris.svg" -o "$spk/PACKAGE_ICON.PNG"
rsvg-convert -w 256 -h 256 "$root/assets/brand/lunaris.svg" -o "$spk/PACKAGE_ICON_256.PNG"
cp "$root/LICENSE" "$spk/LICENSE"

checksum="$(md5sum "$spk/package.tgz" | cut -d' ' -f1)"
cat >"$spk/INFO" <<EOF
package="LunarisServer"
version="$version-1"
os_min_ver="7.0-40000"
displayname="Lunaris Server"
description="Remote desktop for the computers of a home, a shop or a company: their screens from a browser or the Lunaris app, with the server on this NAS. The computers run the Lunaris agent."
arch="noarch"
maintainer="Lunaris"
maintainer_url="https://github.com/collyn/lunaris"
distributor="Lunaris"
distributor_url="https://github.com/collyn/lunaris"
support_url="https://github.com/collyn/lunaris/issues"
helpurl="https://github.com/collyn/lunaris/blob/main/docs/synology.md"
thirdparty="yes"
dsmuidir="app"
dsmappname="com.lunaris.server"
adminport="8090"
adminprotocol="http"
adminurl="/"
ctl_stop="yes"
beta="no"
checksum="$checksum"
EOF

file="$out/lunaris-server-$version-synology.spk"
tar -C "$spk" --owner=0 --group=0 -cf "$file" INFO package.tgz scripts conf WIZARD_UIFILES PACKAGE_ICON.PNG PACKAGE_ICON_256.PNG LICENSE
echo "$file"
