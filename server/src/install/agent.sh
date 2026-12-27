#!/usr/bin/env bash
# Lunaris agent installer for Linux (x86_64), made by the Lunaris server.
#
#   curl -fsSL https://SERVER/install/agent.sh | sudo LUNARIS_INSTALL_TOKEN='TOKEN' bash -s -- [--name NAME]
#   (or: ... | sudo bash -s -- --token TOKEN [--name NAME])
#   curl -fsSL https://SERVER/install/agent.sh | sudo bash -s -- --update
#
# --update: the agent installed here (package or AppImage) becomes this
# server's version; nothing else changes (no token, the agent keeps its
# settings and its place on the server). The same checks as an install.
#
# Installs the Lunaris agent of this server's version from GitHub Releases
# (the .deb with apt, otherwise the AppImage unpacked in /opt/lunaris-agent/app) and joins
# it to the server with the install token (used once, then the agent signs in
# with its own key). Every downloaded file is checked before it is installed:
# its SHA-256 must be the one in the release's SHA256SUMS, whose Ed25519
# signature is checked against the Lunaris release key (by the server, which
# then writes the expected values into this script, or else here with
# OpenSSL 3); anything else stops the installation. The agent has no window;
# it runs as a service:
#   - desktop: the systemd user service lunaris-agent of the desktop user
#     (shares that user's screen), plus the lunaris-capture service (root:
#     unattended capture on Wayland without the portal prompt) and, with apt,
#     the approval helper that is in the agent's package (a tray that asks
#     before anyone connects without the password, and the chat), with the
#     Qt libraries it needs;
#   - headless (a VPS, a server; chosen when the user has no graphical
#     session and no login screen starts at boot, or with --headless): the
#     system service lunaris-agent-system (user lunaris-agent, data in
#     /var/lib/lunaris-agent; computers of other types reached through it,
#     direct access; no screen). Nothing of the desktop is installed: no
#     Qt for the helper (which never starts there), no portal, no PipeWire.
#
# Options:
#   --token TOKEN   install token from the server's web page (or the
#                   LUNARIS_INSTALL_TOKEN environment variable)
#   --name NAME     name shown for this computer (default: its host name)
#   --user USER     desktop user the agent runs for (default: the one who ran sudo)
#   --headless      the system service, without a desktop session
#   --desktop       the desktop user's service, even without a graphical session now
#   --no-helper     do not start the approval helper at login, and install no Qt for it (desktop, apt)
#   --appimage      use the AppImage even where apt is available
#   --update        update the agent installed here (no token needed)
set -euo pipefail

SERVER_URL='@@SERVER_URL@@'
# The server's addresses on its other networks (comma-separated, may be empty).
SERVER_ALTS='@@SERVER_ALTS@@'
VERSION='@@VERSION@@'
CERT_SHA256='@@CERT_SHA256@@'
# The Lunaris release signing key (Ed25519, the base64 of a PEM public key).
RELEASE_KEY='@@RELEASE_KEY@@'
# The SHA-256 of the release files, written in by the server after it
# checked the release's signed SHA256SUMS (empty: checked here instead).
PINNED_AGENT_DEB='@@SHA256_AGENT_DEB@@'
PINNED_APPIMAGE='@@SHA256_APPIMAGE@@'
RELEASE_BASE="https://github.com/collyn/lunaris/releases/download/v${VERSION}"
# The same files on Lunadesk's storage: asked first for the large ones, and
# only kept when they match the checksum. The checksum list itself always
# comes from GitHub (or, checked, from the server).
MIRROR_BASE="https://lunadesk.net/download/lunaris/v${VERSION}"
INSTALL_DIR=/opt/lunaris-agent
SYSTEM_DATA=/var/lib/lunaris-agent

die() { echo "error: $*" >&2; exit 1; }
info() { echo "==> $*"; }

TOKEN="${LUNARIS_INSTALL_TOKEN:-}"
NAME=""
TARGET_USER="${SUDO_USER:-}"
FORCE_APPIMAGE=0
MODE=""
HELPER=1
UPDATE=0
while [ $# -gt 0 ]; do
    case "$1" in
        --token) [ $# -ge 2 ] || die "--token needs a value"; TOKEN="$2"; shift 2 ;;
        --token=*) TOKEN="${1#*=}"; shift ;;
        --name) [ $# -ge 2 ] || die "--name needs a value"; NAME="$2"; shift 2 ;;
        --name=*) NAME="${1#*=}"; shift ;;
        --user) [ $# -ge 2 ] || die "--user needs a value"; TARGET_USER="$2"; shift 2 ;;
        --user=*) TARGET_USER="${1#*=}"; shift ;;
        --headless) MODE=headless; shift ;;
        --desktop) MODE=desktop; shift ;;
        --no-helper) HELPER=0; shift ;;
        --appimage) FORCE_APPIMAGE=1; shift ;;
        --update) UPDATE=1; shift ;;
        -h|--help) sed -n '2,35p' "$0" 2>/dev/null || true; exit 0 ;;
        *) die "unknown option: $1" ;;
    esac
done

if [ "$UPDATE" -eq 0 ]; then
    [ -n "$TOKEN" ] || die "missing install token: set LUNARIS_INSTALL_TOKEN or pass --token (copy the command from the server's web page)"
    [[ "$TOKEN" =~ ^lit_[A-Za-z0-9_-]{16,128}$ ]] || die "this is not an install token (they start with lit_)"
fi
[ "${#NAME}" -le 128 ] || die "--name is longer than 128 characters"
[ "$(uname -s)" = Linux ] || die "this installer is for Linux"
[ "$(uname -m)" = x86_64 ] || die "only x86_64 (amd64) computers are supported, this one is $(uname -m)"
[ "$(id -u)" -eq 0 ] || die "run as root: curl -fsSL <url>/install/agent.sh | sudo LUNARIS_INSTALL_TOKEN=<token> bash -s"
command -v curl >/dev/null || die "curl is needed"
command -v sha256sum >/dev/null || die "sha256sum is needed (coreutils)"
SYSTEMD=0
if [ -d /run/systemd/system ] && command -v systemctl >/dev/null; then SYSTEMD=1; fi

# Whether this computer has a desktop for the agent to share: the user has a
# graphical session now, or the computer starts a display manager (a login
# screen) at boot. sudo drops DISPLAY, so the sessions are asked; the boot
# target is no sign (many server and cloud images boot graphical.target).
has_desktop() {
    [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && return 0
    if command -v loginctl >/dev/null; then
        local s t
        for s in $(loginctl list-sessions --no-legend 2>/dev/null | awk -v u="$TARGET_USER" '$3 == u { print $1 }'); do
            t="$(loginctl show-session "$s" -p Type --value 2>/dev/null || true)"
            case "$t" in x11|wayland|mir) return 0 ;; esac
        done
    fi
    [ -e /etc/systemd/system/display-manager.service ] && return 0
    return 1
}

if [ "$UPDATE" -eq 1 ]; then
    :  # What is installed decides (below).
elif [ -z "$MODE" ]; then
    if [ -z "$TARGET_USER" ] || [ "$TARGET_USER" = root ]; then
        MODE=headless
    elif has_desktop; then
        MODE=desktop
    else
        MODE=headless
    fi
fi
if [ "$UPDATE" -eq 1 ]; then
    :
elif [ "$MODE" = desktop ]; then
    if [ -z "$TARGET_USER" ] || [ "$TARGET_USER" = root ]; then
        die "the desktop agent runs in a desktop user's session, not as root. Run this with sudo from that user's account, add --user <name>, or use --headless."
    fi
    TARGET_HOME="$(getent passwd "$TARGET_USER" | cut -d: -f6 || true)"
    [ -n "$TARGET_HOME" ] && [ -d "$TARGET_HOME" ] || die "user $TARGET_USER has no home folder"
    TARGET_UID="$(id -u "$TARGET_USER")"
    info "Desktop computer: the agent runs in $TARGET_USER's desktop session"
else
    [ "$SYSTEMD" -eq 1 ] || die "the headless agent runs as a systemd service, and systemd is not running here"
    info "Headless computer: the agent runs as the system service lunaris-agent-system"
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
# apt reads the package as its own sandbox user.
chmod 755 "$tmp"

# Release file $1 to $2; $3 as for check_file.
download() {
    info "Downloading $1"
    expect_sum "$1" "$3"
    if curl -fL --proto '=https' --tlsv1.2 --connect-timeout 15 --speed-limit 1024 --speed-time 30 --progress-bar -o "$2" "$MIRROR_BASE/$1" \
        && [ "$(sha256sum "$2" | cut -d' ' -f1)" = "$WANT" ]; then
        return 0
    fi
    info "Not available from lunadesk.net: downloading $1 from GitHub"
    rm -f "$2"
    curl -fL --proto '=https' --tlsv1.2 --retry 3 --progress-bar -o "$2" "$RELEASE_BASE/$1" \
        || die "cannot download $RELEASE_BASE/$1 (is version $VERSION released?)"
}

# The release's SHA256SUMS, checked once: its signature with the release key
# (OpenSSL 3 can check Ed25519; without it only the HTTPS download from
# GitHub vouches for the list) and its first line, which names the version.
SUMS=""
load_sums() {
    [ -n "$SUMS" ] && return 0
    SUMS="$tmp/SHA256SUMS"
    curl -fsSL --proto '=https' --tlsv1.2 --retry 3 -o "$SUMS" "$RELEASE_BASE/SHA256SUMS" \
        || die "cannot download $RELEASE_BASE/SHA256SUMS: the files can't be checked, nothing is installed"
    if [ -n "$RELEASE_KEY" ] && command -v openssl >/dev/null && openssl pkeyutl -help 2>&1 | grep -q -- '-rawin'; then
        curl -fsSL --proto '=https' --tlsv1.2 --retry 3 -o "$tmp/SHA256SUMS.sig" "$RELEASE_BASE/SHA256SUMS.sig" \
            || die "cannot download $RELEASE_BASE/SHA256SUMS.sig: the files can't be checked, nothing is installed"
        printf -- '-----BEGIN PUBLIC KEY-----\n%s\n-----END PUBLIC KEY-----\n' "$RELEASE_KEY" > "$tmp/release-key.pem"
        openssl pkeyutl -verify -pubin -inkey "$tmp/release-key.pem" -rawin \
            -in "$SUMS" -sigfile "$tmp/SHA256SUMS.sig" >/dev/null 2>&1 \
            || die "the signature of SHA256SUMS of release $VERSION is not valid: nothing is installed"
        info "SHA256SUMS: signature checked"
    else
        echo "warning: OpenSSL 3 is not installed: the release's checksum list is trusted for coming from GitHub over HTTPS, its signature is not checked" >&2
    fi
    [ "$(head -n 1 "$SUMS")" = "# lunaris $VERSION" ] \
        || die "SHA256SUMS is not the list of release $VERSION: nothing is installed"
}

# Sets WANT, the SHA-256 release file $1 must have: $2 (written in by the
# server), or else its line in SHA256SUMS.
WANT=""
expect_sum() {
    if [ -n "$2" ]; then
        WANT="$2"
    else
        load_sums
        WANT="$(awk -v f="$1" '($2 == f || $2 == "*" f) && $1 ~ /^[0-9a-f]+$/ && length($1) == 64 { print $1; exit }' "$SUMS")"
    fi
    [ -n "$WANT" ] || die "$1 is not in the checksum list of release $VERSION: nothing is installed"
}

# Refuses file $2 (release file $1) unless its SHA-256 is the expected one
# (expect_sum, with $3).
check_file() {
    local got
    expect_sum "$1" "$3"
    got="$(sha256sum "$2" | cut -d' ' -f1)"
    [ "$got" = "$WANT" ] || die "$1 does not match its checksum (expected $WANT, got $got): nothing is installed"
    info "$1: checksum OK"
}

# The AppImage is unpacked into $INSTALL_DIR/app, owned by root and not
# writable by anyone else, and run from there (its AppRun). The capture
# service recognises the agent by that program file: a FUSE-mounted AppImage
# is served by the user's own process, and its APPIMAGE variable can be set
# by any program, so neither can tell the agent from another program of the
# same user. $INSTALL_DIR/lunaris-agent.AppImage, which the login autostart
# of installs before 0.8.13 starts, becomes a link to that AppRun.
APP_DIR="$INSTALL_DIR/app"
APP_EXE="$APP_DIR/usr/bin/lunaris-agent"
unpack_appimage() {
    local image="$1" work
    install -d -m 755 "$INSTALL_DIR"
    work="$(mktemp -d "$INSTALL_DIR/.unpack.XXXXXX")"
    chmod 755 "$work"
    cp "$image" "$work/lunaris-agent.AppImage"
    chmod 755 "$work/lunaris-agent.AppImage"
    # --appimage-extract needs no FUSE; it writes squashfs-root here.
    (cd "$work" && ./lunaris-agent.AppImage --appimage-extract >/dev/null) \
        || { rm -rf "$work"; die "cannot unpack $image"; }
    [ -x "$work/squashfs-root/AppRun" ] && [ -x "$work/squashfs-root/usr/bin/lunaris-agent" ] \
        || { rm -rf "$work"; die "$image does not hold the Lunaris agent"; }
    # Root's alone to change, everyone's to read and run (the AppImage keeps
    # some folders 0700, which would lock the desktop user out).
    chown -R root:root "$work/squashfs-root"
    chmod -R u+rwX,go+rX,go-w "$work/squashfs-root"
    # The new folder takes the place of the old one at once; a running agent
    # notices its program file changed and starts the new one.
    rm -rf "$APP_DIR.old"
    [ -d "$APP_DIR" ] && mv "$APP_DIR" "$APP_DIR.old"
    mv "$work/squashfs-root" "$APP_DIR"
    rm -rf "$work" "$APP_DIR.old"
    ln -sfn "$APP_DIR/AppRun" "$INSTALL_DIR/lunaris-agent.AppImage.new"
    mv -Tf "$INSTALL_DIR/lunaris-agent.AppImage.new" "$INSTALL_DIR/lunaris-agent.AppImage"
    ln -sfn "$APP_DIR/AppRun" /usr/local/bin/lunaris-agent
}

# The capture service of an AppImage install (the .deb has its own unit).
write_capture_unit() {
    cat > /etc/systemd/system/lunaris-capture.service <<UNIT
# Lunaris capture service: lets the Lunaris agent in the active desktop
# session capture the screen without the Wayland portal prompt, and reach
# the login screen (keyboard and mouse there only). No network. Made by the
# Lunaris installer.
[Unit]
Description=Lunaris capture service (unattended screen capture)
After=systemd-logind.service

[Service]
Type=simple
# AppRun keeps a folder in the config home: one it may write.
Environment=XDG_CONFIG_HOME=/run/lunaris
ExecStart=$APP_DIR/AppRun --capture-service --allow-exe $APP_EXE
# always: back after a stray kill; \`systemctl stop\` still stops it.
Restart=always
RestartSec=2
RuntimeDirectory=lunaris
RuntimeDirectoryMode=0755
CapabilityBoundingSet=CAP_SYS_ADMIN CAP_SYS_PTRACE CAP_DAC_READ_SEARCH
NoNewPrivileges=yes
DevicePolicy=closed
DeviceAllow=char-drm rw
DeviceAllow=/dev/uinput rw
PrivateNetwork=yes
RestrictAddressFamilies=AF_UNIX
IPAddressDeny=any
ProtectSystem=strict
ProtectHome=read-only
PrivateTmp=yes
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectControlGroups=yes
RestrictNamespaces=yes
LockPersonality=yes
SystemCallArchitectures=native
UMask=0077

[Install]
WantedBy=multi-user.target
UNIT
    chmod 644 /etc/systemd/system/lunaris-capture.service
}

# The headless system service of an AppImage install.
write_system_unit() {
    cat > /etc/systemd/system/lunaris-agent-system.service <<UNIT
# Lunaris agent as a system service (headless). Made by the Lunaris installer.
[Unit]
Description=Lunaris agent (headless system service)
After=network-online.target
Wants=network-online.target
ConditionPathExists=$SYSTEM_DATA/agent_config.json

[Service]
Type=simple
ExecStart=$APP_DIR/AppRun --cli --config $SYSTEM_DATA/agent_config.json
User=lunaris-agent
Group=lunaris-agent
WorkingDirectory=$SYSTEM_DATA
StateDirectory=lunaris-agent
StateDirectoryMode=0700
# always: back after a stray kill; \`systemctl stop\` still stops it.
Restart=always
RestartSec=5
CapabilityBoundingSet=
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
DevicePolicy=closed
DeviceAllow=char-drm rw
DeviceAllow=/dev/uinput rw
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectControlGroups=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX AF_NETLINK
RestrictNamespaces=yes
LockPersonality=yes
SystemCallArchitectures=native
UMask=0077

[Install]
WantedBy=multi-user.target
UNIT
    chmod 644 /etc/systemd/system/lunaris-agent-system.service
}

# --update: the agent installed here becomes this version, as it was
# installed (package or AppImage); settings, key and server stay. The
# package's scripts restart the capture and system services; an agent in a
# desktop session restarts by itself once its program file is replaced.
installed() { dpkg-query -W -f='${Status}' "$1" 2>/dev/null | grep -q "install ok installed"; }
if [ "$UPDATE" -eq 1 ]; then
    if command -v dpkg-query >/dev/null && installed lunaris-agent; then
        # The approval helper is in the agent's package (it was one of its
        # own to 0.9.2, which this one replaces).
        debs=("lunaris-agent_${VERSION}_amd64.deb")
        pins=("$PINNED_AGENT_DEB")
        files=()
        for i in "${!debs[@]}"; do
            download "${debs[$i]}" "$tmp/${debs[$i]}" "${pins[$i]}"
            check_file "${debs[$i]}" "$tmp/${debs[$i]}" "${pins[$i]}"
            chmod 644 "$tmp/${debs[$i]}"
            files+=("$tmp/${debs[$i]}")
        done
        info "Installing ${debs[*]}"
        # A desktop gets what the helper needs (Qt) with it; a headless
        # computer, and one whose helper was turned off, nothing more.
        # (Turned off: the package has the helper already, and its login
        # entry was removed.)
        helper_off=0
        if [ "$HELPER" -eq 0 ]; then helper_off=1; fi
        if dpkg -L lunaris-agent 2>/dev/null | grep -qx /usr/bin/lunaris-approval-helper \
            && [ ! -e /etc/xdg/autostart/lunaris-approval-helper.desktop ]; then helper_off=1; fi
        if [ "$helper_off" -eq 0 ] && has_desktop && ! systemctl -q is-enabled lunaris-agent-system.service 2>/dev/null; then
            DEBIAN_FRONTEND=noninteractive apt-get install -y "${files[@]}" \
                || DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${files[@]}"
        else
            DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${files[@]}"
        fi
    elif [ -e "$INSTALL_DIR/lunaris-agent.AppImage" ] || [ -x "$APP_DIR/AppRun" ]; then
        appimage="lunaris-agent-linux-x86_64.AppImage"
        download "$appimage" "$tmp/$appimage" "$PINNED_APPIMAGE"
        check_file "$appimage" "$tmp/$appimage" "$PINNED_APPIMAGE"
        info "Unpacking it into $APP_DIR"
        unpack_appimage "$tmp/$appimage"
        if [ "$SYSTEMD" -eq 1 ]; then
            # Units of an earlier install ran the AppImage file and let its
            # APPIMAGE variable in: written again for the unpacked program.
            [ -f /etc/systemd/system/lunaris-capture.service ] && write_capture_unit
            [ -f /etc/systemd/system/lunaris-agent-system.service ] && write_system_unit
            systemctl daemon-reload || true
            for unit in lunaris-capture.service lunaris-agent-system.service; do
                systemctl try-restart "$unit" >/dev/null 2>&1 || true
            done
        fi
    else
        die "no Lunaris agent is installed here (no lunaris-agent package, no $APP_DIR): install it with the command of the server's Add computer window (Install the agent there)"
    fi
    info "The Lunaris agent is now version $VERSION. An agent in a desktop session restarts by itself within a minute."
    exit 0
fi

if [ "$FORCE_APPIMAGE" -eq 0 ] && command -v apt-get >/dev/null && command -v dpkg >/dev/null; then
    debs=("lunaris-agent_${VERSION}_amd64.deb")
    files=()
    for deb in "${debs[@]}"; do
        download "$deb" "$tmp/$deb" "$PINNED_AGENT_DEB"
        check_file "$deb" "$tmp/$deb" "$PINNED_AGENT_DEB"
        chmod 644 "$tmp/$deb"
        files+=("$tmp/$deb")
    done
    info "Installing ${debs[*]}"
    # A headless computer gets none of the desktop's Recommends (portal,
    # PipeWire, Qt for the approval helper in the package, which only a
    # desktop login starts).
    if [ "$MODE" = headless ]; then
        DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${files[@]}"
    elif [ "$HELPER" -eq 0 ]; then
        DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${files[@]}"
        # A removed configuration file stays removed on updates.
        rm -f /etc/xdg/autostart/lunaris-approval-helper.desktop
    else
        DEBIAN_FRONTEND=noninteractive apt-get install -y "${files[@]}"
    fi
    AGENT_BIN=/usr/bin/lunaris-agent
else
    appimage="lunaris-agent-linux-x86_64.AppImage"
    download "$appimage" "$tmp/$appimage" "$PINNED_APPIMAGE"
    check_file "$appimage" "$tmp/$appimage" "$PINNED_APPIMAGE"
    info "Unpacking it into $APP_DIR"
    unpack_appimage "$tmp/$appimage"
    AGENT_BIN="$APP_DIR/AppRun"
    # Remote keyboard/mouse through /dev/uinput (what the packages install,
    # scripts/linux-host/setup-host.sh).
    cat > /etc/udev/rules.d/60-lunaris-input.rules <<'RULES'
# Lunaris host agent: virtual keyboard/mouse through /dev/uinput.
KERNEL=="uinput", SUBSYSTEM=="misc", OPTIONS+="static_node=uinput", GROUP="input", MODE="0660", TAG+="uaccess"
RULES
    echo uinput > /etc/modules-load.d/60-lunaris.conf
    modprobe uinput 2>/dev/null || true
    if command -v udevadm >/dev/null; then
        udevadm control --reload-rules 2>/dev/null || true
        udevadm trigger --subsystem-match=misc --sysname-match=uinput 2>/dev/null || true
    fi
    if [ "$MODE" = headless ]; then
        # The system service and its account, as the package has them
        # (scripts/packaging/linux/lunaris-agent-system.service).
        if ! getent passwd lunaris-agent >/dev/null; then
            useradd --system --home-dir "$SYSTEM_DATA" --no-create-home --shell /usr/sbin/nologin \
                --user-group lunaris-agent
        fi
        for g in video render input; do
            if getent group "$g" >/dev/null; then usermod -aG "$g" lunaris-agent || true; fi
        done
        write_system_unit
        systemctl daemon-reload || true
    fi
fi

# Unattended capture on Wayland (desktop): the root capture service hands
# the screen to the agent of the active desktop session (no portal prompt).
# The .deb installs and enables it itself; the AppImage gets the same unit
# here. A headless computer has no screen to capture: it is turned off.
CAPTURE_SERVICE=0
if [ "$SYSTEMD" -eq 1 ] && [ "$MODE" = headless ]; then
    systemctl disable --now lunaris-capture.service >/dev/null 2>&1 || true
elif [ "$SYSTEMD" -eq 1 ]; then
    if [ "$AGENT_BIN" != /usr/bin/lunaris-agent ]; then
        info "Installing the capture service (lunaris-capture.service)"
        write_capture_unit
        systemctl daemon-reload || true
    fi
    if systemctl enable --now lunaris-capture.service >/dev/null 2>&1; then
        CAPTURE_SERVICE=1
    else
        echo "warning: the capture service did not start (systemctl status lunaris-capture); Wayland capture will use the portal prompt" >&2
    fi
fi

args=(--enroll --server "$SERVER_URL${SERVER_ALTS:+,$SERVER_ALTS}")
[ -n "$NAME" ] && args+=(--name "$NAME")
[ -n "$CERT_SHA256" ] && args+=(--server-cert-sha256 "$CERT_SHA256")

info "Joining this computer to $SERVER_URL"
# The token goes in the environment, not on the agent's command line.
export LUNARIS_INSTALL_TOKEN="$TOKEN"
if [ "$MODE" = headless ]; then
    # Writes /var/lib/lunaris-agent/agent_config.json (owned by lunaris-agent)
    # and enables and starts lunaris-agent-system.service.
    (cd / && "$AGENT_BIN" --system "${args[@]}") || die "the agent could not be set up (see above)"
else
    # As the desktop user, in that user's environment: writes the config and
    # enables the systemd user service (and the login autostart entry).
    config="$TARGET_HOME/.config/lunaris-agent/agent_config.json"
    (cd "$TARGET_HOME" && runuser -u "$TARGET_USER" -- env -u XDG_CONFIG_HOME \
        HOME="$TARGET_HOME" USER="$TARGET_USER" XDG_RUNTIME_DIR="/run/user/$TARGET_UID" \
        LUNARIS_INSTALL_TOKEN="$TOKEN" "$AGENT_BIN" "${args[@]}" --config "$config") \
        || die "the agent could not be set up (see above)"
fi
unset LUNARIS_INSTALL_TOKEN

if [ "$MODE" = headless ]; then
    cat <<EOF

Lunaris Agent $VERSION is installed and joined to $SERVER_URL as a headless
computer.

  * It runs as the system service lunaris-agent-system (user lunaris-agent,
    data in $SYSTEM_DATA) and starts at boot:
      systemctl status lunaris-agent-system; journalctl -u lunaris-agent-system
  * The computer appears on the server within a few seconds; the install
    token is used then, after that the agent signs in with its own key.
  * State and settings: sudo lunaris-agent --system status
    (changes: on the server's web page, or sudo lunaris-agent --system set ...)
EOF
    exit 0
fi

if [ "$CAPTURE_SERVICE" -eq 1 ]; then
    WAYLAND_NOTE="  * Wayland (GNOME, KDE, ...): the screen is captured through the
    lunaris-capture service, without asking on this screen (only for the
    user of the active desktop session; see systemctl status lunaris-capture)."
else
    WAYLAND_NOTE="  * Wayland (GNOME, KDE, ...): the first remote session asks on this screen
    which monitor to share. Someone has to accept it once; the choice is
    remembered (~/.config/lunaris/screencast-token)."
fi

cat <<EOF

Lunaris Agent $VERSION is installed for $TARGET_USER and joined to $SERVER_URL.

  * It runs in $TARGET_USER's desktop session as the systemd user service
    lunaris-agent (started with the desktop; see above whether it runs
    already). In that session: systemctl --user status lunaris-agent,
    journalctl --user -u lunaris-agent, lunaris-agent status.
  * The computer appears on the server once the agent runs; the install
    token is used then, after that the agent signs in with its own key.
$WAYLAND_NOTE
  * Remote keyboard/mouse works after the next login (/dev/uinput).
EOF
