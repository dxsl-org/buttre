#!/usr/bin/env python3
"""Stage the optional Nôm fonts the installers offer, pinned by SHA-256.

Usage: fetch_fonts.py [--dest DIR] [--strict] [ID ...]

Writes DEST/<id>/ (default target/fonts/<id>/) holding the font files, the
license text (LICENSE.txt) and font.meta, a key=value file the packaging
scripts read. A font directory exists only once every file in it matched its
pinned hash; after a run DEST holds exactly the selected fonts, so a cached
target/ never smuggles a deselected font into an installer.

Selection: the IDs given, else $BUTTRE_FONTS — unset, "1" or "all" for every
font, "0"/"none"/"false" for none, or a comma list of IDs.

A download or hash failure skips that font with a warning and exit 0: the
installers then build without it (product.wxs IncludeFont_*, build_pkg.sh,
build_font_packages.sh). --strict turns it into exit 1.

Python standard library only: it runs on the bare CI runners and on any
developer machine that has Python 3.8+.
"""

import argparse
import hashlib
import os
import shutil
import sys
import urllib.request
import zipfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]

# Bumping a font: change the URLs (pinned to a release tag or commit, never a
# branch), then every sha256 here and the file names in product.wxs.
FONTS = {
    "nomnatong": {
        "title": "Nom Na Tong",
        "label": "Nom Na Tong (khuyên dùng)",
        "version": "5.20",
        "license": "MIT",
        "homepage": "https://github.com/nomfoundation/font",
        "summary": "Nom Na Tong, the Vietnamese Nom Preservation Foundation's Chu Nom font",
        "default": True,
        "downloads": [
            {
                "url": "https://github.com/nomfoundation/font/releases/download/v5.20/NomNaTong-Regular.ttf",
                "sha256": "67a1a68a85566275bbbf72b3501714bbe24628e74f1762ea812a5bd3a8d606e1",
                "name": "NomNaTong-Regular.ttf",
            },
            {
                # The repository LICENSE at the v5.20 tag's commit.
                "url": "https://raw.githubusercontent.com/nomfoundation/font/1a306fe11cce06a12808737431d3d72adec8db8b/LICENSE",
                "sha256": "5a96128ab441fd6df1ca8aa48a7223dfa3c4bd2c001262712373698bb24e8e72",
                "name": "LICENSE.txt",
            },
        ],
        "files": {
            "NomNaTong-Regular.ttf": "67a1a68a85566275bbbf72b3501714bbe24628e74f1762ea812a5bd3a8d606e1",
            "LICENSE.txt": "5a96128ab441fd6df1ca8aa48a7223dfa3c4bd2c001262712373698bb24e8e72",
        },
    },
    "jigmo": {
        "title": "Jigmo",
        "label": "Jigmo (đủ chữ Hán mở rộng B–J)",
        "version": "20250912",
        "license": "CC0-1.0",
        "homepage": "https://kamichikoichi.github.io/jigmo/",
        "summary": "Jigmo, GlyphWiki's CJK font covering every CJK Extension B-J ideograph",
        "default": False,
        "downloads": [
            {
                # The zip kamichikoichi.github.io/jigmo serves, from the repo
                # commit that added it.
                "url": "https://raw.githubusercontent.com/kamichikoichi/jigmo/a6893b2278e39747fc3476465f7fcacf0126bca8/docs/Jigmo-20250912.zip",
                "sha256": "5744c7386d129475d87607ca66d043c8793c65448adeaedc921b6931890e5d0b",
                "members": ["Jigmo.ttf", "Jigmo2.ttf", "Jigmo3.ttf", "LICENSE.txt"],
            },
        ],
        "files": {
            "Jigmo.ttf": "c8f295b9bd8f9f117a76b3a454aaaa1bb5b4babc18e254978c6deb88464e40cf",
            "Jigmo2.ttf": "5da3582efe77e22073b86b3b86b556d7111148a76b957cfb53318a91da2efff0",
            "Jigmo3.ttf": "815b18c1c670103723fe743090559208fdea47dc587ecb057a5a4721ee8dfeff",
            "LICENSE.txt": "437ca31a127c9f1b191ff9a42bb563e5f7e414ae819006dca4635d9fb34aeb94",
        },
    },
}


class FetchError(Exception):
    pass


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def is_complete(font_dir, font_id, font):
    meta = font_dir / "font.meta"
    # A meta from an older manifest means older files too: refetch.
    if not meta.is_file() or meta.read_bytes() != meta_bytes(font_id, font):
        return False
    return all(
        (font_dir / name).is_file() and sha256_file(font_dir / name) == sha
        for name, sha in font["files"].items()
    )


def download(url, target, expected_sha256):
    digest = hashlib.sha256()
    try:
        with urllib.request.urlopen(url, timeout=60) as response, open(target, "wb") as out:
            for chunk in iter(lambda: response.read(1 << 20), b""):
                digest.update(chunk)
                out.write(chunk)
    except OSError as e:  # URLError, HTTPError and socket timeouts are OSErrors
        raise FetchError(f"download failed: {url}: {e}") from e
    if digest.hexdigest() != expected_sha256:
        raise FetchError(
            f"SHA-256 mismatch for {url}: expected {expected_sha256}, got {digest.hexdigest()}"
        )


def meta_bytes(font_id, font):
    font_files = [n for n in font["files"] if n != "LICENSE.txt"]
    lines = [
        f"id={font_id}",
        f"title={font['title']}",
        f"label={font['label']}",
        f"version={font['version']}",
        f"license={font['license']}",
        f"homepage={font['homepage']}",
        f"summary={font['summary']}",
        f"default={1 if font['default'] else 0}",
        f"files={' '.join(font_files)}",
    ]
    # Bytes, not write_text: text mode writes CRLF on Windows, and the bash
    # readers would keep the \r in every value.
    return ("\n".join(lines) + "\n").encode("utf-8")


def fetch(font_id, font, dest):
    partial = dest / f".{font_id}.partial"
    shutil.rmtree(partial, ignore_errors=True)
    partial.mkdir(parents=True)
    try:
        for i, item in enumerate(font["downloads"]):
            print(f"    {item['url']}")
            if "members" in item:
                archive = partial / f".download-{i}"
                download(item["url"], archive, item["sha256"])
                try:
                    with zipfile.ZipFile(archive) as zf:
                        for member in item["members"]:
                            with zf.open(member) as src, open(partial / member, "wb") as out:
                                shutil.copyfileobj(src, out, 1 << 20)
                except (zipfile.BadZipFile, KeyError) as e:
                    raise FetchError(f"bad archive {item['url']}: {e}") from e
                archive.unlink()
            else:
                download(item["url"], partial / item["name"], item["sha256"])
        for name, sha in font["files"].items():
            got = sha256_file(partial / name)
            if got != sha:
                raise FetchError(f"SHA-256 mismatch for {name}: expected {sha}, got {got}")
        (partial / "font.meta").write_bytes(meta_bytes(font_id, font))
        final = dest / font_id
        shutil.rmtree(final, ignore_errors=True)
        partial.rename(final)
    finally:
        shutil.rmtree(partial, ignore_errors=True)


def warn(message):
    if os.environ.get("GITHUB_ACTIONS") == "true":
        print(f"::warning::{message}")
    else:
        print(f"WARN: {message}", file=sys.stderr)


def selected_ids(args_ids):
    if args_ids:
        wanted = args_ids
    else:
        env = os.environ.get("BUTTRE_FONTS", "").strip().lower()
        if env in ("", "1", "all", "true", "yes"):
            wanted = list(FONTS)
        elif env in ("0", "none", "false", "no"):
            wanted = []
        else:
            wanted = [part.strip() for part in env.split(",") if part.strip()]
    unknown = [i for i in wanted if i not in FONTS]
    if unknown:
        sys.exit(f"unknown font id(s): {', '.join(unknown)} (known: {', '.join(FONTS)})")
    return wanted


def main():
    # A piped stdout on Windows runners is cp1252; never die printing "Nôm".
    sys.stdout.reconfigure(errors="replace")
    sys.stderr.reconfigure(errors="replace")
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("ids", nargs="*", metavar="ID", help=f"fonts to stage: {', '.join(FONTS)}")
    parser.add_argument("--dest", type=Path, default=REPO_ROOT / "target" / "fonts")
    parser.add_argument("--strict", action="store_true", help="exit 1 when a font cannot be fetched")
    args = parser.parse_args()

    wanted = selected_ids(args.ids)
    dest = args.dest.resolve()
    dest.mkdir(parents=True, exist_ok=True)

    for font_id in FONTS:
        if font_id not in wanted and (dest / font_id).exists():
            print(f"==> {font_id}: not selected, removing {dest / font_id}")
            shutil.rmtree(dest / font_id)
    if not wanted:
        print("==> Nôm fonts disabled (BUTTRE_FONTS) - installers build without them")
        return 0

    failed = []
    for font_id in wanted:
        font = FONTS[font_id]
        if is_complete(dest / font_id, font_id, font):
            print(f"==> {font_id}: already staged and verified")
            continue
        print(f"==> {font_id}: fetching {font['title']} {font['version']}")
        try:
            fetch(font_id, font, dest)
        except (FetchError, OSError) as e:
            shutil.rmtree(dest / font_id, ignore_errors=True)
            warn(f"Nôm font '{font_id}' skipped, installers build without it: {e}")
            failed.append(font_id)
            continue
        print(f"==> {font_id}: staged in {dest / font_id}")

    if failed and args.strict:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
