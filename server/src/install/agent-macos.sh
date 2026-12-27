#!/bin/bash
# Lunaris agent installer for macOS (13 or later), served by the Lunaris server
# at /install/agent-macos.sh with this server's address and version filled in.
#
#   curl -fsSL <server>/install/agent-macos.sh | bash -s -- --token lit_...
#
# Run it as the person who uses this Mac (not with sudo): the agent runs in
# their session (LaunchAgents), where macOS lets it see the screen.
# It downloads Lunaris.app from the GitHub release of the server's version,
# checks it (the release's signed SHA256SUMS), puts it in /Applications (or
# ~/Applications without the right to write there), joins this computer to
# the server and starts the agent and its menu bar icon at login.
#
#   --token lit_...   the install token (or LUNARIS_INSTALL_TOKEN)
#   --name NAME       the computer's name on the server (default: its own)
#   --update          update the Lunaris.app installed here (no token needed)
set -euo pipefail

SERVER_URL='@@SERVER_URL@@'
# The server's addresses on its other networks (comma-separated, may be empty).
SERVER_ALTS='@@SERVER_ALTS@@'
VERSION='@@VERSION@@'
CERT_SHA256='@@CERT_SHA256@@'
RELEASE_KEY='@@RELEASE_KEY@@'
PINNED_MAC_X86_64='@@SHA256_MAC_X86_64@@'
PINNED_MAC_ARM64='@@SHA256_MAC_ARM64@@'
RELEASE_BASE="https://github.com/collyn/lunaris/releases/download/v${VERSION}"
# The same files on Lunadesk's storage: asked first for the large ones, and
# only kept when they match the checksum. The checksum list itself always
# comes from GitHub (or, checked, from the server).
MIRROR_BASE="https://lunadesk.net/download/lunaris/v${VERSION}"

die() { echo "error: $*" >&2; exit 1; }
info() { echo "==> $*"; }

TOKEN="${LUNARIS_INSTALL_TOKEN:-}"
NAME=""
UPDATE=0
while [ $# -gt 0 ]; do
    case "$1" in
        --token) [ $# -ge 2 ] || die "--token needs a value"; TOKEN="$2"; shift 2 ;;
        --token=*) TOKEN="${1#*=}"; shift ;;
        --name) [ $# -ge 2 ] || die "--name needs a value"; NAME="$2"; shift 2 ;;
        --name=*) NAME="${1#*=}"; shift ;;
        --update) UPDATE=1; shift ;;
        -h|--help) sed -n '2,17p' "$0" 2>/dev/null || true; exit 0 ;;
        *) die "unknown option: $1" ;;
    esac
done

[ "$(uname -s)" = Darwin ] || die "this installer is for macOS"
[ "$(id -u)" -ne 0 ] || die "run this as the person using this Mac, without sudo (the agent runs in their session)"
major="$(sw_vers -productVersion | cut -d. -f1)"
[ "$major" -ge 13 ] || die "macOS 13 or later is needed (this Mac has $(sw_vers -productVersion))"
if [ "$UPDATE" -eq 0 ]; then
    [ -n "$TOKEN" ] || die "missing install token: set LUNARIS_INSTALL_TOKEN or pass --token (copy the command from the server's web page)"
    [[ "$TOKEN" =~ ^lit_[A-Za-z0-9_-]{16,128}$ ]] || die "this is not an install token (they start with lit_)"
fi
[ "${#NAME}" -le 128 ] || die "--name is longer than 128 characters"

case "$(uname -m)" in
    x86_64) ARCH=x86_64; PINNED="$PINNED_MAC_X86_64" ;;
    arm64) ARCH=arm64; PINNED="$PINNED_MAC_ARM64" ;;
    *) die "unsupported processor: $(uname -m)" ;;
esac
ZIP="Lunaris-${VERSION}-macos-${ARCH}.zip"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

download() {
    info "Downloading $1"
    expect_sum "$1"
    if curl -fL --proto '=https' --tlsv1.2 --connect-timeout 15 --speed-limit 1024 --speed-time 30 --progress-bar -o "$2" "$MIRROR_BASE/$1" \
        && [ "$(shasum -a 256 "$2" | cut -d' ' -f1)" = "$WANT" ]; then
        return 0
    fi
    info "Not available from lunadesk.net: downloading $1 from GitHub"
    rm -f "$2"
    curl -fL --proto '=https' --tlsv1.2 --retry 3 --progress-bar -o "$2" "$RELEASE_BASE/$1" \
        || die "cannot download $RELEASE_BASE/$1 (is version $VERSION released for macOS?)"
}

# Sets WANT, the SHA-256 release file $1 must have: the one the server wrote
# in, or else its line in the release's SHA256SUMS (whose signature is checked where OpenSSL 3 is
# installed; the LibreSSL of macOS can't, then HTTPS from GitHub vouches).
WANT=""
expect_sum() {
    local sums="$tmp/SHA256SUMS"
    [ -z "$WANT" ] || return 0
    if [ -n "$PINNED" ]; then
        WANT="$PINNED"
    else
        curl -fsSL --proto '=https' --tlsv1.2 --retry 3 -o "$sums" "$RELEASE_BASE/SHA256SUMS" \
            || die "cannot download $RELEASE_BASE/SHA256SUMS: the files can't be checked, nothing is installed"
        if [ -n "$RELEASE_KEY" ] && command -v openssl >/dev/null && openssl pkeyutl -help 2>&1 | grep -q -- '-rawin'; then
            curl -fsSL --proto '=https' --tlsv1.2 --retry 3 -o "$sums.sig" "$RELEASE_BASE/SHA256SUMS.sig" \
                || die "cannot download $RELEASE_BASE/SHA256SUMS.sig: nothing is installed"
            printf -- '-----BEGIN PUBLIC KEY-----\n%s\n-----END PUBLIC KEY-----\n' "$RELEASE_KEY" > "$tmp/key.pem"
            openssl pkeyutl -verify -pubin -inkey "$tmp/key.pem" -rawin -in "$sums" -sigfile "$sums.sig" >/dev/null 2>&1 \
                || die "the signature of SHA256SUMS of release $VERSION is not valid: nothing is installed"
            info "SHA256SUMS: signature checked"
        else
            echo "warning: OpenSSL 3 is not installed: the checksum list is trusted for coming from GitHub over HTTPS" >&2
        fi
        [ "$(head -n 1 "$sums")" = "# lunaris $VERSION" ] || die "SHA256SUMS is not the list of release $VERSION: nothing is installed"
        WANT="$(awk -v f="$1" '($2 == f || $2 == "*" f) && length($1) == 64 { print $1; exit }' "$sums")"
    fi
    [ -n "$WANT" ] || die "$1 is not in the checksum list of release $VERSION: nothing is installed"
}

# Refuses file $2 (release file $1) unless it has that SHA-256.
check_file() {
    local got
    expect_sum "$1"
    got="$(shasum -a 256 "$2" | cut -d' ' -f1)"
    [ "$got" = "$WANT" ] || die "$1 does not match its checksum (expected $WANT, got $got): nothing is installed"
    info "$1: checksum OK"
}

# Where it goes: an installed one is replaced where it is.
if [ -d "/Applications/Lunaris.app" ]; then
    DEST=/Applications
elif [ -d "$HOME/Applications/Lunaris.app" ]; then
    DEST="$HOME/Applications"
elif [ -w /Applications ]; then
    DEST=/Applications
else
    DEST="$HOME/Applications"
fi
APP="$DEST/Lunaris.app"
[ "$UPDATE" -eq 0 ] || [ -d "$APP" ] || die "no Lunaris.app is installed here: install it with the command of the server's Add computer window"

download "$ZIP" "$tmp/$ZIP"
check_file "$ZIP" "$tmp/$ZIP"
ditto -x -k "$tmp/$ZIP" "$tmp/unpacked"
[ -x "$tmp/unpacked/Lunaris.app/Contents/MacOS/lunaris-agent" ] || die "$ZIP does not hold Lunaris.app"

# Stop the running ones before replacing them (their LaunchAgents start the
# new ones again).
uid="$(id -u)"
for label in com.lunaris.agent com.lunaris.approval-helper; do
    launchctl bootout "gui/$uid/$label" >/dev/null 2>&1 || true
done
mkdir -p "$DEST"
info "Installing $APP"
rm -rf "$APP.new"
ditto "$tmp/unpacked/Lunaris.app" "$APP.new"
rm -rf "$APP"
mv "$APP.new" "$APP"
# Downloaded by curl, not a browser: no quarantine to clear, but a copy made
# another way may carry one.
xattr -dr com.apple.quarantine "$APP" 2>/dev/null || true
AGENT="$APP/Contents/MacOS/lunaris-agent"

if [ "$UPDATE" -eq 1 ]; then
    for label in com.lunaris.agent com.lunaris.approval-helper; do
        plist="$HOME/Library/LaunchAgents/$label.plist"
        [ -f "$plist" ] && launchctl bootstrap "gui/$uid" "$plist" >/dev/null 2>&1 || true
    done
    info "Lunaris is now version $VERSION."
    exit 0
fi

args=(--enroll --server "$SERVER_URL${SERVER_ALTS:+,$SERVER_ALTS}")
[ -n "$NAME" ] && args+=(--name "$NAME")
[ -n "$CERT_SHA256" ] && args+=(--server-cert-sha256 "$CERT_SHA256")
info "Joining this computer to $SERVER_URL"
LUNARIS_INSTALL_TOKEN="$TOKEN" "$AGENT" "${args[@]}" || die "the agent could not be set up (see above)"

# The two permissions macOS asks the person here for.
open "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture" 2>/dev/null || true
cat <<EOF

Lunaris $VERSION is installed in $APP and joined to $SERVER_URL.

  * The agent and the Lunaris icon in the menu bar start at login
    (LaunchAgents com.lunaris.agent and com.lunaris.approval-helper; logs in
    ~/Library/Logs/Lunaris).
  * macOS asks for two permissions, in System Settings > Privacy & Security:
      - Screen & System Audio Recording: turn on "Lunaris" (the picture
        and the sound). Opened for you now.
      - Accessibility: turn on "Lunaris" (the mouse and the keyboard).
    Without them a session shows nothing or can't be controlled.
EOF
