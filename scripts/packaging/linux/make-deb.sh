#!/usr/bin/env bash
# Builds the Linux .debs (Ubuntu 24.04+, Debian 13+):
#   lunaris-agent_<ver>_<arch>.deb   the agent: command line and services, no Qt
#                                    (desktops and headless servers alike), with
#                                    lunaris-approval-helper in it: the tray of
#                                    the person at the computer (connection
#                                    requests, chat). Only the helper uses Qt,
#                                    so Qt is recommended, not required: a
#                                    server installs none of it
#                                    (apt --no-install-recommends).
#                                    With it too lunaris-client, the stream
#                                    window that lunaris:// links open (Qt,
#                                    recommended like the helper's). It was a
#                                    package of its own to 0.10: this one
#                                    takes its place. The agent runs only once
#                                    the computer is added to a server
#                                    (--enroll): a computer that only views
#                                    others runs none of it.
# Run on the build distro: dpkg-shlibdeps computes the shared-library
# dependencies (Qt, PipeWire, libva, ...) against it.
#
# One package serves every release from the build distro (Ubuntu 24.04) up, so
# the Qt dependencies name both spellings of each library package, see
# qt_package_alternatives. scripts/packaging/linux/smoke-deb.sh installs and
# starts the result on each supported release.
#
# Usage: make-deb.sh <cargo target dir> <output dir> <static ffmpeg prefix>
# Env:   HELPER=0             the package without the helper and the viewer (no Qt on the build computer)
set -euo pipefail

TARGET="$1"; OUT="$(mkdir -p "$2" && cd "$2" && pwd)"; FFMPEG="$3"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
ARCH="$(dpkg --print-architecture)"

# Loaded at runtime (QML imports, Qt platform plugins), so invisible to shlibdeps.
QML_COMMON="qml6-module-qtquick, qml6-module-qtquick-controls, qml6-module-qtquick-layouts, \
qml6-module-qtquick-templates, qml6-module-qtquick-window, qml6-module-qtqml-workerscript, \
qml6-module-qt-labs-platform, qt6-qpa-plugins"

# Ubuntu 24.04 ships the Qt libraries as libqt6gui6t64, libqt6widgets6t64,
# libqt6opengl6t64 ...; Ubuntu 26.04 (Qt 6.10) and Debian 13 (Qt 6.8) name them
# libqt6gui6, libqt6widgets6, libqt6opengl6 again, with no Provides for the old
# names (libqt6core6t64 kept its name). Without the second name apt refuses the
# package there: "Depends: libqt6gui6t64 but it is not installable". The
# libraries are the same public Qt 6 ABI on 64-bit, so either name will do:
#   libqt6gui6t64 (>= 6.1.2)  ->  libqt6gui6t64 (>= 6.1.2) | libqt6gui6 (>= 6.1.2)
qt_package_alternatives() {
    sed -E 's/(libqt6[a-z0-9-]+)t64( \([^)]*\))?/\1t64\2 | \1\2/g'
}

# VA-API drivers: mesa-va-drivers covers AMD; Intel GPUs need Intel's own
# driver (iHD, Broadwell and newer), which Ubuntu does not install by
# default. Without it VAAPI and Quick Sync cannot start and the agent
# encodes on the CPU ("Failed to initialise VAAPI connection").
INTEL_VA="intel-media-va-driver | intel-media-va-driver-non-free"


# Maintainer scripts of the agent: the service account, remote input
# (uinput), the capture service (unattended capture on Wayland without the
# portal prompt, docs/linux-capture-service.md) and the system service
# (headless computers: installed, enabled only by `lunaris-agent --system
# --enroll`). The user service is enabled per user by `--enroll`.
agent_scripts() {
    local root="$1"
    cat > "$root/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = configure ]; then
    if command -v systemd-sysusers >/dev/null; then
        systemd-sysusers lunaris-agent.conf >/dev/null 2>&1 || true
    fi
    if ! getent passwd lunaris-agent >/dev/null; then
        adduser --system --group --home /var/lib/lunaris-agent --no-create-home \
            --shell /usr/sbin/nologin lunaris-agent >/dev/null 2>&1 || true
        for g in video render input; do
            if getent group "$g" >/dev/null; then adduser lunaris-agent "$g" >/dev/null 2>&1 || true; fi
        done
    fi
    modprobe uinput 2>/dev/null || true
    if command -v udevadm >/dev/null; then
        udevadm control --reload-rules 2>/dev/null || true
        udevadm trigger --subsystem-match=misc --sysname-match=uinput 2>/dev/null || true
    fi
    if [ -d /run/systemd/system ]; then
        systemctl daemon-reload >/dev/null 2>&1 || true
        if [ -z "$2" ]; then
            systemctl enable --now lunaris-capture.service >/dev/null 2>&1 || true
        else
            # Upgrade: keep the admin's choices, run the new binary. (Agents
            # run by users restart themselves once their file is replaced.)
            # 0.8.15 shows the login screen through the capture service, on
            # X11 too: installs from before then (which left it off on X11
            # desktops) get it once.
            if dpkg --compare-versions "$2" lt 0.8.15; then
                systemctl enable lunaris-capture.service >/dev/null 2>&1 || true
            fi
            # The capture service runs while enabled, also when something
            # stopped it (try-restart alone would leave it off).
            if systemctl -q is-enabled lunaris-capture.service 2>/dev/null; then
                systemctl restart lunaris-capture.service >/dev/null 2>&1 || true
            fi
            systemctl try-restart lunaris-agent-system.service >/dev/null 2>&1 || true
            # Installed again after a removal: what was on starts again. (On an
            # upgrade both run already, and starting them changes nothing.)
            for u in lunaris-agent-system.service lunaris-agent-update.path; do
                if systemctl -q is-enabled "$u" 2>/dev/null; then systemctl start "$u" >/dev/null 2>&1 || true; fi
            done
        fi
        # Updates from the server's web page (agent/src/update_helper.rs):
        # on with a new install and once on an upgrade from before them;
        # afterwards the admin's choice stays. (Never restarted here: this
        # may be running inside lunaris-agent-update.service.)
        systemd-tmpfiles --create lunaris-agent-update.conf >/dev/null 2>&1 || true
        if [ -z "$2" ] || dpkg --compare-versions "$2" lt 0.9.9; then
            systemctl enable --now lunaris-agent-update.path >/dev/null 2>&1 || true
        fi
    fi
fi
EOF
    cat > "$root/DEBIAN/prerm" <<'EOF'
#!/bin/sh
set -e
# Stopped, not disabled: dpkg takes an install after a removal for an upgrade
# (it still knows the old version), and that keeps what is enabled. A purge
# forgets it.
if [ "$1" = remove ] && [ -d /run/systemd/system ]; then
    systemctl stop lunaris-capture.service lunaris-agent-system.service lunaris-agent-update.path >/dev/null 2>&1 || true
fi
EOF
    cat > "$root/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if [ -d /run/systemd/system ]; then
    systemctl daemon-reload >/dev/null 2>&1 || true
fi
# Purge: the system service's data (its config holds the agent key) goes
# too; the users' own configs (~/.config/lunaris-agent) stay.
if [ "$1" = purge ]; then
    rm -rf /var/lib/lunaris-agent
    rm -f /etc/systemd/system/*.wants/lunaris-capture.service \
        /etc/systemd/system/*.wants/lunaris-agent-system.service \
        /etc/systemd/system/*.wants/lunaris-agent-update.path
fi
EOF
    chmod 755 "$root/DEBIAN/postinst" "$root/DEBIAN/prerm" "$root/DEBIAN/postrm"
}

# build <kind> <binary> <qt: yes|no> <extra Depends> <extra Recommends> <Suggests> <description>
build() {
    local kind="$1" bin="$2" qt="$3" extra_deps="$4" recommends="$5" suggests="$6" description="$7"
    local name="lunaris-$kind"
    local work; work="$(mktemp -d)"
    local root="$work/$name"

    "$HERE/stage.sh" "$kind" "$bin" "$root" "$FFMPEG"
    strip --strip-unneeded "$root/usr/bin/$name"
    install -Dm644 "$ROOT/LICENSE" "$root/usr/share/doc/$name/copyright"

    mkdir -p "$work/debian"
    printf 'Source: %s\n' "$name" > "$work/debian/control"
    local shlibs
    shlibs="$(cd "$work" && dpkg-shlibdeps -O -e "$root/usr/bin/$name" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')"
    # The helper, in the agent's package: what it needs (Qt) is recommended.
    local takes_over=""
    if [[ "$kind" == agent && "${HELPER:-1}" != 0 ]]; then
        local helper="$TARGET/release/lunaris-approval-helper"
        "$HERE/stage.sh" approval-helper "$helper" "$root" "$FFMPEG"
        strip --strip-unneeded "$root/usr/bin/lunaris-approval-helper"
        local helper_libs
        helper_libs="$(cd "$work" && dpkg-shlibdeps -O -e "$root/usr/bin/lunaris-approval-helper" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')"
        if grep -q 'private-abi' <<<"$helper_libs"; then
            echo "error: lunaris-approval-helper uses Qt private API ($helper_libs): it would only run with the build distro's Qt" >&2
            exit 1
        fi
        # Without the packages the agent itself needs already (libc6, ...).
        helper_libs="$(tr ',' '\n' <<<"$helper_libs" | sed 's/^ *//' \
            | awk 'NR == FNR { have[$1] = 1; next } !($1 in have)' <(tr ',' '\n' <<<"$shlibs" | sed 's/^ *//') - \
            | paste -sd, | sed 's/,/, /g')"
        helper_libs="$(qt_package_alternatives <<<"$helper_libs")"
        recommends="$recommends, $helper_libs, $QML_COMMON, qt6-wayland"
        # It was a package of its own (to 0.9.2): this one takes its place.
        takes_over="lunaris-approval-helper"

        # The stream window, a package of its own to 0.10: in this one now.
        local client="$TARGET/release/client-desktop"
        "$HERE/stage.sh" client "$client" "$root" "$FFMPEG"
        strip --strip-unneeded "$root/usr/bin/lunaris-client"
        local client_libs
        client_libs="$(cd "$work" && dpkg-shlibdeps -O -e "$root/usr/bin/lunaris-client" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')"
        if grep -q 'private-abi' <<<"$client_libs"; then
            echo "error: lunaris-client uses Qt private API ($client_libs): it would only run with the build distro's Qt" >&2
            exit 1
        fi
        client_libs="$(tr ',' '\n' <<<"$client_libs" | sed 's/^ *//' \
            | awk 'NR == FNR { have[$1] = 1; next } !($1 in have)' <(tr ',' '\n' <<<"$shlibs, $helper_libs" | sed 's/^ *//') - \
            | paste -sd, | sed 's/,/, /g')"
        client_libs="$(qt_package_alternatives <<<"$client_libs")"
        if [[ -n "$client_libs" ]]; then recommends="$recommends, $client_libs"; fi
        recommends="$recommends, qml6-module-qtmultimedia, qml6-module-qtquick-shapes, xdg-utils"
        takes_over="$takes_over lunaris-client"
    fi
    if [[ "$qt" == yes ]]; then
        # A dependency on Qt's private ABI pins the package to the exact Qt
        # version of the build distro; the alternatives below would then
        # promise too much.
        if grep -q 'private-abi' <<<"$shlibs"; then
            echo "error: $name uses Qt private API ($shlibs): it would only run with the build distro's Qt" >&2
            exit 1
        fi
        shlibs="$(qt_package_alternatives <<<"$shlibs")"
        extra_deps=", $QML_COMMON$extra_deps"
        recommends="qt6-wayland$recommends"
    else
        # The agent runs on servers without any desktop: no Qt at all.
        if grep -qi 'qt6' <<<"$shlibs"; then
            echo "error: $name links Qt ($shlibs); it must not" >&2
            exit 1
        fi
        recommends="${recommends#, }"
    fi

    mkdir -p "$root/DEBIAN"
    {
        echo "Package: $name"
        echo "Version: $VERSION"
        echo "Architecture: $ARCH"
        echo "Maintainer: Lunaris <noreply@lunaris.invalid>"
        echo "Section: net"
        echo "Priority: optional"
        echo "Homepage: https://github.com/collyn/lunaris"
        echo "Installed-Size: $(du -sk "$root" | cut -f1)"
        echo "Depends: $shlibs$extra_deps"
        if [[ -n "$recommends" ]]; then echo "Recommends: $recommends"; fi
        if [[ -n "$suggests" ]]; then echo "Suggests: $suggests"; fi
        if [[ -n "$takes_over" ]]; then
            local list provides=""
            list="$(sed 's/ /, /g' <<<"$takes_over")"
            for p in $takes_over; do provides="${provides:+$provides, }$p (= $VERSION)"; done
            echo "Conflicts: $list"
            echo "Replaces: $list"
            echo "Provides: $provides"
        fi
        echo "Description: $description"
    } > "$root/DEBIAN/control"

    if [[ "$kind" == agent ]]; then agent_scripts "$root"; fi
    # Files under /etc are the admin's to change (and to keep on upgrades).
    if [[ -d "$root/etc" ]]; then
        (cd "$root" && find etc -type f -printf '/%p\n') > "$root/DEBIAN/conffiles"
    fi

    dpkg-deb --build --root-owner-group "$root" "$OUT/${name}_${VERSION}_${ARCH}.deb" >/dev/null
    echo "Built $OUT/${name}_${VERSION}_${ARCH}.deb"
    dpkg-deb --field "$OUT/${name}_${VERSION}_${ARCH}.deb" Depends
    rm -rf "$work"
}

# The agent: Wayland capture through the portal needs xdg-desktop-portal and
# PipeWire, hardware encoding the VA-API drivers: only where there is a
# screen, so recommended, not required (a VPS installs none of it).
build agent "$TARGET/release/lunaris-agent" no "" \
    ", xdg-desktop-portal, pipewire, mesa-va-drivers, $INTEL_VA" \
    "" \
    "Lunaris remote desktop: viewer, agent and tray
 The Lunaris app for the computers of a Lunaris server.
 .
 lunaris-client is the low-latency window of a remote computer, opened from
 the server's web page (Open in the Lunaris app, lunaris:// links), with
 hardware video decoding (VAAPI, NVDEC), sound, clipboard, file transfer
 and game controllers.
 .
 lunaris-agent shares this computer once it is added to a server
 (lunaris-agent --enroll; until then nothing of it runs). On a desktop it
 runs as the systemd user service lunaris-agent: unattended KMS capture
 through the lunaris-capture service (Wayland without the portal prompt),
 PipeWire/portal or X11 otherwise, hardware encoding (VAAPI, NVENC, Quick
 Sync) and remote keyboard/mouse through uinput. On a headless server it
 runs as the system service lunaris-agent-system (RDP, VNC and Sunshine
 sources, direct access).
 .
 lunaris-approval-helper is the tray of the person at the computer: it asks
 before anyone connects without the access password and shows the chat.
 .
 Only the viewer and the tray use Qt, which is recommended, not required: a
 server needs none of it."
