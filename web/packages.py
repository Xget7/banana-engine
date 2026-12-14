#!/usr/bin/env python3
"""Add Roblox client packages to the folder the lab server serves to the tab.

The tab never downloads packages itself: it reads what this machine holds
(relay.mjs). Rook's own downloader fills the folder as a native run needs
paths; this adds packages by name, for the version the folder already holds,
the way Rook's does (crates/rook-content/src/resolver/packages.rs): the zip
from Roblox's deployment CDN, checked against the version's manifest, then
extracted beside the target and moved into place.

    python3 packages.py                 # what the folder holds and lacks
    python3 packages.py extracontent-models.zip content-sounds.zip
"""

import hashlib
import io
import os
import shutil
import sys
import urllib.request
import zipfile
from pathlib import Path, PurePosixPath

SETUP = "https://setup.rbxcdn.com"
# Each content package and the folder it extracts to, as Rook lists them.
FOLDERS = {
    "content-avatar.zip": "avatar",
    "content-configs.zip": "configs",
    "content-fonts.zip": "fonts",
    "content-models.zip": "models",
    "content-sky.zip": "sky",
    "content-sounds.zip": "sounds",
    "content-textures2.zip": "textures",
    "extracontent-luapackages.zip": "ExtraContent/LuaPackages",
    "extracontent-models.zip": "ExtraContent/models",
    "extracontent-textures.zip": "ExtraContent/textures",
    "extracontent-translations.zip": "ExtraContent/translations",
    "content-platform-dictionaries.zip": "PlatformContent/pc/shared_compression_dictionaries",
    "content-platform-fonts.zip": "PlatformContent/pc/fonts",
    "content-terrain.zip": "PlatformContent/pc/terrain",
    "content-textures3.zip": "PlatformContent/pc/textures",
}


def manifest(text):
    """The manifest's packages: name, MD5, packed size, unpacked size, four lines each after the header."""
    lines = [line.strip() for line in text.splitlines() if line.strip()]
    if not lines or lines[0] != "v0":
        raise SystemExit("the package manifest isn't one this reads (no v0 header)")
    rows = lines[1:]
    return {
        rows[i].lower(): (rows[i + 1], int(rows[i + 2]))
        for i in range(0, len(rows) - 3, 4)
    }


def fetch(url, most):
    request = urllib.request.Request(
        url, headers={"user-agent": "Mozilla/5.0 (compatible; asset-relay)"}
    )
    with urllib.request.urlopen(request, timeout=120) as answer:
        body = answer.read(most + 1)
    if len(body) > most:
        raise SystemExit(f"{url} is larger than the manifest says")
    return body


def extract(body, to):
    """Unpack a package. Its entries name files with backslashes; none may leave the folder."""
    with zipfile.ZipFile(io.BytesIO(body)) as archive:
        for entry in archive.infolist():
            name = PurePosixPath(entry.filename.replace("\\", "/"))
            if entry.filename.endswith(("/", "\\")) or not name.parts:
                continue
            if name.is_absolute() or ".." in name.parts:
                raise SystemExit(f"{entry.filename!r} would leave the package's folder")
            at = to.joinpath(*name.parts)
            at.parent.mkdir(parents=True, exist_ok=True)
            with archive.open(entry) as source, open(at, "wb") as out:
                shutil.copyfileobj(source, out)


def main(names):
    root = Path(
        os.environ.get("ROBLOX_PACKAGES")
        or Path.home() / "Library/Application Support/Rook/content/packages"
    )
    version = (root / "version.txt").read_text().strip()
    packages = manifest((root / "manifest.txt").read_text())
    if not names:
        for name, folder in FOLDERS.items():
            held = "held" if (root / folder).is_dir() else "absent"
            size = packages.get(name, ("", 0))[1]
            print(f"{held:7} {name:36} {size / 1e6:6.1f} MB  {folder}")
        return
    for name in names:
        folder = FOLDERS.get(name.lower())
        if folder is None:
            raise SystemExit(f"{name}: not a content package ({', '.join(FOLDERS)})")
        target = root / folder
        if target.is_dir():
            print(f"{name}: already in {target}")
            continue
        md5, packed = packages[name.lower()]
        body = fetch(f"{SETUP}/{version}-{name.lower()}", packed)
        found = hashlib.md5(body).hexdigest()
        if found.lower() != md5.lower():
            raise SystemExit(f"{name}: MD5 {found} isn't the manifest's {md5}")
        partial = target.with_name(f".{target.name}.partial-{os.getpid()}")
        shutil.rmtree(partial, ignore_errors=True)
        extract(body, partial)
        target.parent.mkdir(parents=True, exist_ok=True)
        partial.rename(target)
        files = sum(1 for at in target.rglob("*") if at.is_file())
        print(
            f"{name}: {len(body) / 1e6:.1f} MB for {version}, {files} files in {target}"
        )


if __name__ == "__main__":
    main(sys.argv[1:])
