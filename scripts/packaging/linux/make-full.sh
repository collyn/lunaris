#!/usr/bin/env bash
# Makes the full package from a built lunaris-agent one: the same package
# (same name and version, so it is updated like it) with the server's static
# program beside it, /usr/lib/lunaris/lunaris-server. Nothing of the server
# runs or is installed by the package: "Set up a server here" in the app
# (This computer) runs its `install` (agent/src/own_server.rs), or in a
# terminal: sudo /usr/lib/lunaris/lunaris-server install. That makes a server
# of its own (/usr/local/bin, its own updates), which the app's package never
# touches again.
#
# Usage: make-full.sh <lunaris-agent .deb|.rpm|.pkg.tar.zst> <static x86-64 lunaris-server> <output dir>
# Output: Lunaris-<version>-Ubuntu-Debian-Full.deb | -Fedora-Full.rpm | -Arch-Full.pkg.tar.zst
# Needs: dpkg-deb | rpmbuild, rpm2cpio, cpio | bsdtar, zstd
set -euo pipefail

PKG="$(readlink -f "${1:?package}")"; SERVER="$(readlink -f "${2:?server binary}")"; OUT="$(mkdir -p "$3" && cd "$3" && pwd)"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
PAYLOAD=usr/lib/lunaris/lunaris-server

case "$(file -b "$SERVER")" in
    *x86-64*static*) ;;
    *) echo "error: $SERVER is not a static x86-64 program" >&2; exit 1 ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
root="$work/root"
mkdir "$root"

# The version of the package given and of this checkout are the same.
same_version() {
    [[ "$1" == "$VERSION" ]] || { echo "error: $PKG is version $1, not $VERSION" >&2; exit 1; }
}

case "$PKG" in
*.deb)
    same_version "$(dpkg-deb -f "$PKG" Version)"
    dpkg-deb -R "$PKG" "$root"
    install -Dm755 "$SERVER" "$root/$PAYLOAD"
    size="$(du -sk --exclude=DEBIAN "$root" | cut -f1)"
    sed -i "s/^Installed-Size: .*/Installed-Size: $size/" "$root/DEBIAN/control"
    out="$OUT/Lunaris-$VERSION-Ubuntu-Debian-Full.deb"
    dpkg-deb --build --root-owner-group "$root" "$out" >/dev/null
    ;;
*.rpm)
    same_version "$(rpm -qp --nosignature --qf '%{VERSION}' "$PKG")"
    release="$(rpm -qp --nosignature --qf '%{RELEASE}' "$PKG")"
    (cd "$root" && rpm2cpio "$PKG" | cpio -idm --quiet)
    # rpmbuild makes these links itself.
    rm -rf "$root/usr/lib/.build-id"
    install -Dm755 "$SERVER" "$root/$PAYLOAD"
    mkdir "$work/none"
    # Its release is a little higher: dnf then installs it over the package
    # without the server.
    rpmbuild -bb "$HERE/lunaris.spec" \
        --define "_topdir $work/rpmbuild" \
        --define "_build_id_links none" \
        --define "lunaris_version $VERSION" \
        --define "dist .${release#1.}.full" \
        --define "full 1" \
        --define "stage_agent $root" \
        --define "stage_helper $work/none" \
        --define "stage_client $work/none" >"$work/log" 2>&1 || { tail -40 "$work/log" >&2; exit 1; }
    out="$OUT/Lunaris-$VERSION-Fedora-Full.rpm"
    find "$work/rpmbuild/RPMS" -name '*.rpm' -exec cp {} "$out" \;
    ;;
*.pkg.tar.zst)
    bsdtar -xpf "$PKG" -C "$root"
    same_version "$(sed -n 's/^pkgver = \(.*\)-[^-]*$/\1/p' "$root/.PKGINFO")"
    install -Dm755 "$SERVER" "$root/$PAYLOAD"
    cd "$root"
    size="$(find . -mindepth 1 -maxdepth 1 ! -name '.*' -exec find {} -type f -printf '%s\n' \; | awk '{ n += $1 } END { print n }')"
    sed -i "s/^size = .*/size = $size/" .PKGINFO
    rm .MTREE
    meta=(); for f in .BUILDINFO .PKGINFO .INSTALL; do [[ -f $f ]] && meta+=("$f"); done
    # As makepkg writes them; every file root's.
    LC_ALL=C bsdtar -czf .MTREE --format=mtree --uid 0 --gid 0 --uname root --gname root \
        --options='!all,use-set,type,uid,gid,mode,time,size,sha256,link' "${meta[@]}" *
    out="$OUT/Lunaris-$VERSION-Arch-Full.pkg.tar.zst"
    LC_ALL=C bsdtar -cf - --uid 0 --gid 0 --uname root --gname root .MTREE "${meta[@]}" * | zstd -q -19 -T0 -f -o "$out"
    ;;
*) echo "error: unknown package: $PKG" >&2; exit 1 ;;
esac
echo "Built $out"
