#!/usr/bin/env python3
"""Write the license notices of everything the browser build ships.

The WASM links some 140 crates (MIT, Apache-2.0, BSD, Zlib, ISC, Unicode,
one MPL-2.0) and embeds fonts: Liberation Sans (OFL-1.1, assets/fonts) and
egui's default fonts (OFL-1.1 and the Ubuntu Font Licence). Their licenses
ask that the notice travel with the binary. This lists each crate that the
wasm32 build of rebellion-app links (normal dependencies, from Cargo.lock,
offline), its license expression and repository, followed by the license
texts found in its source. Release review W11, 2026-12-05.

Usage: python3 scripts/third-party-licenses.py OUTPUT
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "wasm32-unknown-unknown"
NOTICE = re.compile(r"^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE|COPYRIGHT)", re.IGNORECASE)


def cargo(*args):
    env = dict(os.environ)
    env["PATH"] = "/usr/bin:/bin:" + str(Path.home() / ".cargo/bin") + ":" + env.get("PATH", "")
    return subprocess.run(["cargo", *args], cwd=ROOT, env=env, check=True,
                          capture_output=True, text=True).stdout


def linked_packages():
    """name, version of every non-workspace crate the wasm build links."""
    tree = cargo("tree", "-q", "--offline", "-p", "rebellion-app", "--target", TARGET,
                 "-e", "normal", "--prefix", "none", "--format", "{p}")
    seen = set()
    for line in tree.splitlines():
        parts = line.replace(" (*)", "").split()
        if len(parts) < 2 or not parts[1].startswith("v"):
            continue
        if len(parts) > 2 and parts[2].startswith("(/"):
            continue  # a workspace crate: ours, under the project's LICENSE
        seen.add((parts[0], parts[1][1:]))
    return seen


def notices(directory):
    texts = []
    for entry in sorted(Path(directory).iterdir()):
        if entry.is_file() and NOTICE.match(entry.name):
            texts.append((entry.name, entry.read_text(errors="replace").strip()))
    return texts


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    wanted = linked_packages()
    metadata = json.loads(cargo("metadata", "--offline", "--format-version", "1",
                                "--filter-platform", TARGET))
    packages = sorted((p for p in metadata["packages"] if (p["name"], p["version"]) in wanted),
                      key=lambda p: (p["name"], p["version"]))
    missing = wanted - {(p["name"], p["version"]) for p in packages}
    if missing:
        sys.exit(f"not in cargo metadata: {sorted(missing)}")

    out = [
        "Rebellion Reborn: third-party notices for the browser build",
        "",
        "Rebellion Reborn itself is under the MIT license (LICENSE). The game's",
        "data is not part of this build: each player supplies their own copy.",
        "Star Wars and Star Wars: Rebellion are trademarks of Lucasfilm Ltd.;",
        "this is a fan project, not affiliated with or endorsed by Lucasfilm,",
        "Disney or LucasArts.",
        "",
        "Fonts embedded in the WASM:",
        "- Liberation Sans Regular and Bold: SIL Open Font License 1.1",
        "  (text below, from assets/fonts/LICENSE-OFL.txt).",
        "- egui's default fonts (Ubuntu-Light, Hack, Noto Emoji, emoji-icon-font),",
        "  in the epaint_default_fonts crate: their licenses are among its",
        "  notices below.",
        "",
        f"Rust crates linked into the WASM ({len(packages)}):",
        "",
    ]
    for p in packages:
        out.append(f"- {p['name']} {p['version']}: {p.get('license') or 'see its notices'}"
                   + (f" ({p['repository']})" if p.get("repository") else ""))
    out += ["", "=" * 72, "SIL Open Font License 1.1 (Liberation Sans)", "=" * 72, "",
            (ROOT / "assets/fonts/LICENSE-OFL.txt").read_text().strip(), ""]
    without = []
    for p in packages:
        directory = Path(p["manifest_path"]).parent
        texts = notices(directory)
        # epaint_default_fonts keeps its fonts' licenses beside them as .txt.
        fonts = directory / "fonts"
        if fonts.is_dir():
            texts += [(f"fonts/{entry.name}", entry.read_text(errors="replace").strip())
                      for entry in sorted(fonts.iterdir()) if entry.suffix == ".txt"]
        if not texts:
            without.append(p)
            continue
        for name, text in texts:
            out += ["=" * 72, f"{p['name']} {p['version']}: {name}", "=" * 72, "", text, ""]
    if without:
        out += ["=" * 72, "Crates whose source ships no license file", "=" * 72, "",
                "Their license is the expression listed above; its standard text",
                "applies (the MIT and Apache-2.0 texts appear above under other crates).", ""]
        out += [f"- {p['name']} {p['version']}: {p.get('license')}" for p in without]
        out.append("")
    Path(sys.argv[1]).write_text("\n".join(out))
    print(f"{sys.argv[1]}: {len(packages)} crates, {len(without)} without a license file")


if __name__ == "__main__":
    main()
