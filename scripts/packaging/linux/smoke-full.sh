#!/usr/bin/env bash
# Installs the full package (make-full.sh) as root in a bare container: over
# the package without the server (a person who has the app already), and
# checks that the app stays whole, the server's program came along and runs,
# and no server was set up by it.
#
# usage: smoke-full.sh <dir with lunaris-agent and Lunaris-*-Full packages>
set -euo pipefail
cd "${1:?usage: smoke-full.sh <dir with the packages>}"
. /etc/os-release
PAYLOAD=/usr/lib/lunaris/lunaris-server

case " $ID ${ID_LIKE:-} " in
*" debian "*)
    export DEBIAN_FRONTEND=noninteractive
    # apt reads a local package as the _apt user.
    stage="$(mktemp -d)"; chmod 755 "$stage"; cp lunaris-agent_*_amd64.deb Lunaris-*-Full.deb "$stage/"
    apt-get -o Acquire::Retries=5 update -qq
    apt-get install -y -qq --no-install-recommends "$stage"/lunaris-agent_*.deb >/dev/null
    apt-get install -y -qq --no-install-recommends "$stage"/Lunaris-*-Full.deb >/dev/null
    owned() { dpkg -S "$1" | grep -q '^lunaris-agent:'; }
    ;;
*" fedora "*)
    dnf -y -q install --setopt=install_weak_deps=False ./lunaris-agent-*.x86_64.rpm >/dev/null
    dnf -y -q install --setopt=install_weak_deps=False ./Lunaris-*-Full.rpm >/dev/null
    owned() { rpm -qf "$1" | grep -q '^lunaris-agent-'; }
    ;;
*" arch "*)
    pacman -Syu --noconfirm --needed >/dev/null
    pacman -U --noconfirm ./lunaris-agent-*.pkg.tar.zst >/dev/null
    pacman -U --noconfirm ./Lunaris-*-Full.pkg.tar.zst >/dev/null
    # Every file as the package says (its .MTREE).
    pacman -Qkk lunaris-agent
    owned() { pacman -Qqo "$1" | grep -qx lunaris-agent; }
    ;;
*) echo "smoke-full: unknown system $ID" >&2; exit 2 ;;
esac

fail() { echo "smoke-full: FAILED on $PRETTY_NAME: $1" >&2; exit 1; }
[[ -x "$PAYLOAD" ]] || fail "$PAYLOAD is missing"
owned "$PAYLOAD" || fail "$PAYLOAD is not the package's"
[[ "$(stat -c '%U:%G %a' "$PAYLOAD")" == "root:root 755" ]] || fail "$PAYLOAD: $(stat -c '%U:%G %a' "$PAYLOAD")"
"$PAYLOAD" help >/dev/null || fail "the server's program does not run"
for b in lunaris-agent lunaris-client lunaris-approval-helper; do [[ -x /usr/bin/$b ]] || fail "/usr/bin/$b is missing"; done
lunaris-agent --help >/dev/null || fail "lunaris-agent does not run"
for f in /etc/lunaris /var/lib/lunaris /usr/local/bin/lunaris-server /etc/systemd/system/lunaris-server.service; do
    [[ ! -e $f ]] || fail "the package set up a server ($f)"
done
echo "smoke-full: OK on $PRETTY_NAME"
