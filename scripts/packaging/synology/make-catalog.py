#!/usr/bin/env python3
"""The Package Center catalog of a release's Synology package.

    make-catalog.py <spk> <version> <repository> <output file>

writes <output file> (synology-catalog.json, attached to the release): the
package source's answer, {"packages": [one entry]}, with the package's
download link on the release and its md5, size and icons. The package
source DSM is pointed at, https://lunadesk.net/synology/index.json, is the
Lunadesk Worker handing out the latest release's catalog (docs/synology.md).

DSM offers an update when the version changes, so a published version
keeps its file.
"""
import hashlib
import json
import sys
import tarfile


def info_of(spk: str) -> dict:
    with tarfile.open(spk) as tar:
        text = tar.extractfile("INFO").read().decode()
    info = {}
    for line in text.splitlines():
        if "=" in line:
            key, value = line.split("=", 1)
            info[key.strip()] = value.strip().strip('"')
    return info


def entry(spk: str, version: str, repository: str) -> dict:
    info = info_of(spk)
    if not info.get("version", "").startswith(version + "-"):
        sys.exit(f"{spk} is version {info.get('version')}, not {version}")
    data = open(spk, "rb").read()
    file = spk.replace("\\", "/").rsplit("/", 1)[-1]
    # The icons of the tagged sources (scripts/packaging/synology/images).
    images = f"https://raw.githubusercontent.com/{repository}/v{version}/scripts/packaging/synology/images"
    return {
        "package": info["package"],
        "version": info["version"],
        "dname": info["displayname"],
        "desc": info["description"],
        "price": 0,
        "download_count": 0,
        "link": f"https://github.com/{repository}/releases/download/v{version}/{file}",
        "size": len(data),
        "md5": hashlib.md5(data).hexdigest(),
        "sha256": hashlib.sha256(data).hexdigest(),
        "thumbnail": [f"{images}/lunaris_72.png", f"{images}/lunaris_256.png"],
        "thumbnail_retina": [f"{images}/lunaris_256.png"],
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
        "changelog": f"https://github.com/{repository}/releases/tag/v{version}",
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


def main() -> None:
    spk, version, repository, out = sys.argv[1:5]
    catalog = {"packages": [entry(spk, version, repository)]}
    with open(out, "w") as f:
        json.dump(catalog, f, indent=2)
        f.write("\n")
    print(json.dumps(catalog, indent=2))


if __name__ == "__main__":
    main()
