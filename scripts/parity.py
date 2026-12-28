#!/usr/bin/env python3
"""The web page and the app keep the same functions.

What each of them can do is read from the code, not from a list somebody has
to remember to update:

  api       the server's addresses (server/src/lib.rs), used by one or both
  messages  what a session says to the computer and hears from it
            (common/src/lib.rs `SignalingMessage`), known by one or both
  settings  what the web page keeps for a person (localStorage "lunaris_…");
            the app has them under other names

What one of them writes another way is in parity.json under "spelled": the
text that stands for it in the code of "web" or "app", which must be there.

One that only one of them has must be in scripts/parity.json, with the reason
("only") or as still to be made ("todo"). A new one that is in neither fails
the check, and so does an entry that is no longer true.

  python3 scripts/parity.py          checks; exit code 1 when something is off
  python3 scripts/parity.py --list   what one of them still misses
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LISTED = ROOT / "scripts" / "parity.json"


def read(folder, *endings):
    """The code under `folder`, without its tests and comments' prose."""
    out = []
    for path in sorted((ROOT / folder).rglob("*")):
        if path.suffix not in endings or "test" in path.name.lower() or "node_modules" in path.parts:
            continue
        text = path.read_text(encoding="utf-8")
        if path.suffix == ".rs":
            text = text.split("#[cfg(test)]\nmod ")[0]
        out.append(re.sub(r"^\s*(///?|//!|\*).*$", "", text, flags=re.M))
    return "\n".join(out)


def shape(path):
    """An address with its variable parts and query left out."""
    path = re.sub(r"\$\{[^}]*\}|\{[^}]*\}", "*", path.split("?")[0])
    return path.rstrip("/")


def api(web, app):
    server = (ROOT / "server/src/lib.rs").read_text(encoding="utf-8")
    routes = {shape(r) for r in re.findall(r'\.route\(\s*"(/(?:api|ws)/[^"]+)"', server)}

    def used(code):
        found = re.findall(r"/(?:api|ws)/(?:\$\{(?:[^{}]|\{[^}]*\})*\}|[\w*/{}.-])+", code)
        return {shape(re.sub(r"\$\{(?:[^{}]|\{[^}]*\})*\}", "*", f)) for f in found}

    web_uses, app_uses = used(web), used(app)
    # The app joins "/api/admin/hosts/{}/" with the rest (host_settings.rs).
    app_uses |= {"/api/admin/hosts/*/" + rest for rest in re.findall(r'path\(&?id, "([\w/-]+)"\)', app)}
    return {r: (r in web_uses, r in app_uses) for r in routes if r in web_uses or r in app_uses}


def messages(web, app):
    common = (ROOT / "common/src/lib.rs").read_text(encoding="utf-8")
    body = re.search(r"pub enum SignalingMessage \{\n(.*?)\n\}\n", common, re.S).group(1)
    names = re.findall(r"^    (\w+)\s*(?:\{|\(|,)", body, re.M)
    known = {n: (bool(re.search(rf"['\"]{n}['\"]", web)), bool(re.search(rf"\b{n}\b", app))) for n in names}
    return {n: k for n, k in known.items() if any(k)}


def settings(web):
    keys = set(re.findall(r"['\"`](lunaris_[a-z0-9_]+)['\"`]", web))
    return {k: (True, False) for k in keys}


def main():
    listed = json.loads(LISTED.read_text(encoding="utf-8"))
    web = read("web/src", ".ts", ".tsx")
    app = read("client-qml/src", ".rs", ".cpp", ".h") + read("client-qml/qml", ".qml")
    found = {"api": api(web, app), "messages": messages(web, app), "settings": settings(web)}

    wrong, todo = [], []
    for name, texts in listed["spelled"].items():
        kind = next((k for k in found if name in found[k]), None)
        if not kind:
            wrong.append(f"spelled: {name} is in neither; take it out of parity.json")
            continue
        for side, text in texts.items():
            if text not in (web if side == "web" else app):
                wrong.append(f"spelled: {name}: the {side} has no `{text}` any more")
        on_web, in_app = found[kind][name]
        found[kind][name] = (on_web or "web" in texts, in_app or "app" in texts)
    for kind, all_of in found.items():
        told = listed[kind]
        for name, (on_web, in_app) in sorted(all_of.items()):
            has = "web" if on_web else "app"
            entry = told.get(name)
            if on_web and in_app:
                if entry:
                    wrong.append(f"{kind}: {name} is in both now; take it out of parity.json")
            elif not entry:
                other = "the app" if on_web else "the web page"
                wrong.append(f"{kind}: {name} is missing in {other}: make it there, or give the reason in parity.json")
            elif entry.get("in") != has:
                wrong.append(f"{kind}: {name} is only in: {has}, not {entry.get('in')}")
            elif "todo" in entry:
                todo.append(f"{'app' if on_web else 'web'} misses: {entry['todo']}  ({name})")
            elif not entry.get("only"):
                wrong.append(f"{kind}: {name} has no reason")
        for name in sorted(set(told) - set(all_of)):
            wrong.append(f"{kind}: {name} is in neither; take it out of parity.json")

    both = sum(a and b for kind in found.values() for a, b in kind.values())
    total = sum(len(kind) for kind in found.values())
    if "--list" in sys.argv:
        print("\n".join(sorted(todo)) or "Nothing is missing.")
    print(f"{both} of {total} in both, {len(todo)} still to be made, {total - both - len(todo) - len(wrong)} of one only on purpose.")
    if wrong:
        print("\n".join(wrong), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
