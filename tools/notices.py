"""Regenerate the Windows release notices with Python 3.10+ and Cargo.

This maps the reviewed licenses in Cargo.lock. Check nested licenses, embedded
assets, and any new or changed dependencies when updating the lockfile.
"""

import json
import re
import subprocess
from collections import defaultdict
from pathlib import Path
from textwrap import fill

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-pc-windows-msvc"


def read(path):
    return "\n".join(line.rstrip() for line in path.read_text("utf-8-sig").splitlines()).strip()


def generate():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET],
        cwd=ROOT,
    ))
    packages = sorted(
        (p for p in metadata["packages"] if p["id"] != metadata["resolve"]["root"]),
        key=lambda p: (p["name"], p["version"]),
    )
    locations = {p["name"]: Path(p["manifest_path"]).parent for p in packages}
    apache = read(locations["codespan-reporting"] / "LICENSE")
    boost = read(locations["error-code"] / "LICENSE")
    parts = defaultdict(list)
    parts[apache].append("Rust standard library (The Rust Project Developers, https://thanks.rust-lang.org)")

    for p in packages:
        name, version, expression = p["name"], p["version"], p["license"]
        label = f"{name} {version}"
        folder = Path(p["manifest_path"]).parent
        files = {f.name.lower(): f for f in sorted(folder.iterdir()) if f.is_file()}
        if not expression or (" AND " in expression and name not in {"dpi", "unicode-ident", "epaint_default_fonts"}):
            raise ValueError(f"Review {label} ({expression})")
        if "Apache-2.0" in expression:
            parts[apache].append(label)
            for key, path in files.items():
                if "apache" in key or key == "license":
                    for line in read(path).splitlines():
                        if re.match(r"^Copyright (?:\(c\)|\d)", line.strip()):
                            parts[line.strip()].append(label)
        elif expression == "BSL-1.0":
            parts[boost].append(label)
        elif expression == "CC0-1.0":
            parts["CC0 1.0 Universal\nhttps://creativecommons.org/publicdomain/zero/1.0/legalcode"].append(label)
        elif expression in {"MIT", "Unlicense OR MIT", "Unicode-3.0", "ISC", "Zlib"}:
            choices = ("license-mit", "license", "license.md", "license.txt")
            license_file = next(files[k] for k in choices if k in files)
            parts[read(license_file)].append(label)
        else:
            raise ValueError(f"Review {label} ({expression})")

        for key, path in files.items():
            if key.startswith(("notice", "copyright")):
                parts[read(path)].append(label)
        if name == "dpi":
            parts[read(folder / "LICENSE-LIBM-MIT")].append(label + " (libm)")
        if name == "unicode-ident":
            parts[read(folder / "LICENSE-UNICODE")].append(label + " (Unicode data)")
        if name == "tracing-core":
            parts[read(folder / "src/spin/LICENSE")].append(label + " (spin)")
        if name == "egui-phosphor":
            # Font metadata points to the homepage license. The crate README
            # also credits https://github.com/phosphor-icons/web/blob/master/LICENSE.
            mit = read(folder / "LICENSE-MIT").split("Permission is hereby granted", 1)[1]
            parts["MIT License\n\nCopyright (c) 2020 Phosphor Icons\n"
                  "Copyright (c) 2020-2021 Phosphor Icons\n\nPermission is hereby granted" + mit].append(
                "Phosphor Icons (Phosphor.ttf)"
            )
        if name == "epaint_default_fonts":
            fonts = folder / "fonts"
            parts[read(fonts / "Hack-Regular.txt")].append("Hack Regular")
            parts[read(fonts / "emoji-icon-font-mit-license.txt")].append("Emoji Icon Font")
            # Copyright lines from the fonts' name tables.
            noto = "Copyright 2013 Google Inc. All Rights Reserved.\n\n"
            ubuntu = "Copyright 2011 Canonical Ltd.\n\n"
            parts[noto + read(fonts / "OFL.txt")].append("Noto Emoji Regular")
            parts[ubuntu + read(fonts / "UFL.txt")].append("Ubuntu Light")

    sections = [
        "DriverDeck third-party notices\n==============================\n\n"
        f"Windows x64 dependencies, including build tools, and bundled fonts.\n"
        "Where a license choice is available, the selected terms appear below.\n"
        "Supplemental notices follow the applicable package licenses.\n"
        "See Cargo.lock for package checksums. Regenerate with python tools/notices.py."
    ]
    for notice, labels in parts.items():
        sections.append(fill(", ".join(labels), width=80, break_on_hyphens=False) + "\n\n" + notice)
    return ("\n\n" + "-" * 78 + "\n\n").join(sections) + "\n"


if __name__ == "__main__":
    (ROOT / "THIRD-PARTY-NOTICES.txt").write_text(generate(), encoding="utf-8", newline="\n")
