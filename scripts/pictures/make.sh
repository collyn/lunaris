#!/usr/bin/env bash
# Makes the pictures of the README (docs/images) and of the guide
# (docs/guide/images) again, with sample data only:
#   scripts/pictures/make.sh [-l en|vi] <chapter>...     (no chapter: all)
# A chapter is chapters/<name>.qml (the app, off screen) and/or
# chapters/<name>.cjs (the web page). See kit/ for what they can use.
#
# Everything runs in a box of its own (bubblewrap): no network, an own /tmp,
# no input devices, not this computer's Lunaris. Needs sudo without a
# password for the network part, bwrap, Xvfb, Qt's qmltestrunner, Chrome,
# node with playwright, Pillow. SERVER and AGENT name the programs shown.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); cd "$here/../.."
langs="en vi"
if [ "${1:-}" = -l ]; then langs=$2; shift 2; fi
[ $# -gt 0 ] || set -- $(cd "$here/chapters" && ls | sed 's/\.[^.]*$//' | sort -u)

if [ -z "${LUNARIS_PICTURES_BOX:-}" ]; then
  mkdir -p "$here/out"
  export NODE_PATH=${NODE_PATH:-$(npm root -g)}
  empty=(); for d in "$HOME/.config/lunaris-agent" "$HOME/.lunaris" /run/lunaris /var/lib/lunaris; do [ -d "$d" ] && empty+=(--tmpfs "$d"); done
  exec sudo -n unshare -n bash -c 'ip link set lo up
    ip link add d0 type veth peer name d1; ip link set d1 up; ip addr add 10.9.0.1/24 dev d0; ip link set d0 up multicast on; ip route add default dev d0
    u=$1 g=$2; shift 2; exec setpriv --reuid "$u" --regid "$g" --init-groups "$@"' box "$(id -u)" "$(id -g)" \
    env -u DISPLAY -u WAYLAND_DISPLAY -u XAUTHORITY -u XDG_CURRENT_DESKTOP HOME="$HOME" PATH="$PATH" NODE_PATH="$NODE_PATH" LUNARIS_PICTURES_BOX=1 \
      DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent CHROME="${CHROME:-$(command -v google-chrome chromium | head -1)}" \
      SERVER="${SERVER:-/usr/local/bin/lunaris-server}" AGENT="${AGENT:-/usr/bin/lunaris-agent}" \
    bwrap --dev-bind / / --tmpfs /tmp --unshare-pid --proc /proc --tmpfs /run/user "${empty[@]}" \
      --ro-bind /dev/null /dev/uinput --ro-bind /dev/null /dev/uhid --die-with-parent \
      bash "$here/make.sh" -l "$langs" "$@"
fi

export OUT=$here/out
if [ ! -f "$OUT/screen-work.png" ] || [ "$here/kit/desktop.html" -nt "$OUT/screen-work.png" ]; then node "$here/kit/screens.cjs" "$OUT"; fi
runner=$(command -v qmltestrunner6 || command -v qmltestrunner || echo /usr/lib/qt6/bin/qmltestrunner)
bad=0
for chapter in "$@"; do
  # Only what this run makes is turned into the pictures below.
  started=$(mktemp)
  for lang in $langs; do
    if [ "$chapter" = readme ] && [ "$lang" != en ]; then continue; fi
    export CHAPTER=$chapter PICTURE_LANG=$lang
    if [ -f "$here/chapters/$chapter.qml" ]; then
      locale=en_US.UTF-8; if [ "$lang" = vi ]; then locale=vi_VN.UTF-8; fi
      set +e
      QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_QUICK_CONTROLS_STYLE=Basic LC_ALL=$locale LANG=$locale \
        "$runner" -import client-qml/tests/offscreen/stubs -input "$here/chapters/$chapter.qml" 2>&1 \
        | grep -E "picture |^FAIL|Actual|Expected|Loc:|Error|^Totals"
      [ "${PIPESTATUS[0]}" = 0 ] || bad=1
      set -e
    fi
    if [ -f "$here/chapters/$chapter.cjs" ]; then node "$here/chapters/$chapter.cjs" || bad=1; fi
  done
  STARTED=$started python3 - <<'PY'
import os
from pathlib import Path
from PIL import Image
chapter, since = os.environ["CHAPTER"], Path(os.environ["STARTED"]).stat().st_mtime
for f in sorted(Path(os.environ["OUT"]).glob(chapter + "-*.png")):
    if f.stat().st_mtime < since: continue
    if chapter == "readme": to = Path("docs/images") / (f.stem[len("readme-"):-len("-en")] + ".webp")
    else: to = Path("docs/guide/images") / (f.stem + ".webp")
    to.parent.mkdir(parents=True, exist_ok=True)
    Image.open(f).convert("RGB").save(to, quality=88, method=6)
    print(to, to.stat().st_size // 1024, "KB")
PY
done
exit $bad
