#!/usr/bin/env python3
"""The Package Center source of the server: a static site for GitHub Pages.

    make-catalog.py <spk> <version> <download url of the spk> <site url> <output folder>

writes <output folder>/index.json (what DSM reads: Package Center, Settings,
Package Sources, location <site url>/index.json), the package's icons and
an index.html for people who open the address in a browser.

A static source answers every NAS the same: the package is "noarch" (both
processors inside, build-spk.sh) and DSM keeps out what its version is too
old for (os_min_ver). DSM offers an update when the version changes, so a
published version keeps its file.
"""
import hashlib
import json
import os
import sys
import tarfile


def info_of(spk: str) -> dict:
    with tarfile.open(spk) as tar:
        text = tar.extractfile("INFO").read().decode()
        icons = {name: tar.extractfile(name).read() for name in ("PACKAGE_ICON.PNG", "PACKAGE_ICON_256.PNG")}
    info = {}
    for line in text.splitlines():
        if "=" in line:
            key, value = line.split("=", 1)
            info[key.strip()] = value.strip().strip('"')
    info["_icons"] = icons
    return info


def main() -> None:
    spk, version, link, site, out = sys.argv[1:6]
    site = site.rstrip("/")
    info = info_of(spk)
    if not info.get("version", "").startswith(version + "-"):
        sys.exit(f"{spk} is version {info.get('version')}, not {version}")
    data = open(spk, "rb").read()
    os.makedirs(os.path.join(out, "images"), exist_ok=True)
    with open(os.path.join(out, "images", "lunaris_72.png"), "wb") as f:
        f.write(info["_icons"]["PACKAGE_ICON.PNG"])
    with open(os.path.join(out, "images", "lunaris_256.png"), "wb") as f:
        f.write(info["_icons"]["PACKAGE_ICON_256.PNG"])
    package = {
        "package": info["package"],
        "version": info["version"],
        "dname": info["displayname"],
        "desc": info["description"],
        "price": 0,
        "download_count": 0,
        "link": link,
        "size": len(data),
        "md5": hashlib.md5(data).hexdigest(),
        "sha256": hashlib.sha256(data).hexdigest(),
        "thumbnail": [f"{site}/images/lunaris_72.png", f"{site}/images/lunaris_256.png"],
        "thumbnail_retina": [f"{site}/images/lunaris_256.png"],
        "snapshot": [],
        "qinst": False,
        "qstart": True,
        "qupgrade": True,
        "depsers": None,
        "deppkgs": None,
        "conflictpkgs": None,
        "start": True,
        "startable": "yes",
        "maintainer": info["maintainer"],
        "maintainer_url": info["maintainer_url"],
        "distributor": info["distributor"],
        "distributor_url": info["distributor_url"],
        "support_url": info["support_url"],
        "changelog": f"Lunaris {version}: https://github.com/collyn/lunaris/releases/tag/v{version}",
        "thirdparty": True,
        "category": 0,
        "subcategory": 0,
        "type": 0,
        "silent_install": False,
        "silent_uninstall": False,
        "silent_upgrade": False,
        "auto_upgrade_from": None,
        "os_min_ver": info["os_min_ver"],
        "firmware": info["os_min_ver"],
        "beta": False,
    }
    with open(os.path.join(out, "index.json"), "w") as f:
        json.dump({"packages": [package]}, f, indent=2)
        f.write("\n")
    with open(os.path.join(out, "index.html"), "w") as f:
        f.write(f"""<!doctype html>
<meta charset="utf-8">
<title>Lunaris for Synology</title>
<h1>Lunaris Server for Synology DSM 7</h1>
<p>In DSM: <b>Package Center → Settings → Package Sources → Add</b>, name <code>Lunaris</code>,
location <code>{site}/index.json</code>. Lunaris Server {version} then shows under
<b>Community</b>. Or download <a href="{link}">the package</a> and use <b>Manual Install</b>.</p>
<p><a href="https://github.com/collyn/lunaris/blob/main/docs/synology.md">Installing on a Synology NAS</a></p>
""")
    print(json.dumps(package, indent=2))


if __name__ == "__main__":
    main()
