"""Writes the licenses of everything compiled into the programs.

Usage: python tools/licenses.py TARGET OUTPUT_FOLDER

Only needs Python and Cargo. Fails when the license text of a library is unknown.
"""

import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

LICENSE_FILE = re.compile(r"licen[cs]e|^(copying|copyright|notice|ofl|ufl)", re.IGNORECASE)

# Words found in the text of each license.
WORDS = {
    "0BSD": "Permission to use, copy, modify, and/or distribute",
    "Apache-2.0": "Apache License",
    "BSD-2-Clause": "Redistribution and use in source and binary forms",
    "BSD-3-Clause": "Redistribution and use in source and binary forms",
    "ISC": "Permission to use, copy, modify, and/or distribute",
    "MIT": "Permission is hereby granted, free of charge",
    "OFL-1.1": "SIL Open Font License",
    "Ubuntu-font-1.0": "Ubuntu Font Licence",
    "Unicode-3.0": "Unicode License V3",
    "Unlicense": "This is free and unencumbered software",
    "Zlib": "This software is provided 'as-is'",
}

ROOT = Path(__file__).parent.parent
# From https://github.com/mingw-w64/mingw-w64 (COPYING.MinGW-w64-runtime).
MINGW = ROOT / "tools/mingw-w64-license.txt"


def compiled_packages(target: str) -> list[dict]:
    """Every package linked into the programs: no build tool, macro or test."""
    tree = cargo("tree", f"--target={target}", "--edges=normal,no-proc-macro", "--prefix=none", "--no-dedupe")
    linked = {tuple(line.split()[:2]) for line in tree.splitlines()}
    packages = json.loads(cargo("metadata", f"--filter-platform={target}", "--format-version=1"))["packages"]
    # This project itself has no source.
    found = [p for p in packages if p["source"] and (p["name"], "v" + p["version"]) in linked]
    if len(found) != len(linked) - 1:
        sys.exit("The two lists of Cargo do not match.")
    return sorted(found, key=lambda p: (p["name"], p["version"]))


def cargo(*arguments: str) -> str:
    command = ["cargo", *arguments, "--locked"]
    return subprocess.run(command, check=True, stdout=subprocess.PIPE, encoding="utf-8", cwd=ROOT).stdout


def is_license(file: Path) -> bool:
    if file.suffix.lower() not in ("", ".0", ".md", ".txt", ".mit", ".apache", ".html"):
        return False
    # Fonts come with a text of the same name, or of any name.
    beside_font = file.suffix == ".txt" and any(file.parent.glob("*.ttf"))
    return beside_font or bool(LICENSE_FILE.search(file.name))


def license_texts(package: dict) -> list[str]:
    folder = Path(package["manifest_path"]).parent
    files = sorted(f for f in folder.rglob("*") if f.is_file() and is_license(f))
    texts = [f.read_text(encoding="utf-8", errors="replace").strip() for f in files]
    if folder not in [f.parent for f in files] and "MIT" in names(package["license"] or ""):
        # Some libraries only declare the MIT license: join its usual text.
        authors = ", ".join(package["authors"]) or f"the {package['name']} authors"
        mit = (ROOT / "LICENSE").read_text(encoding="utf-8").strip()
        texts.append(re.sub(r"Copyright \(c\) .*", lambda _: f"Copyright (c) {authors}", mit))
    return texts


def names(expression: str) -> list[str]:
    return re.findall(r"[\w.-]+", expression)


def is_complete(expression: str, texts: list[str]) -> bool:
    """Each part of « A AND (B OR C) » needs the text of one of its licenses."""
    everything = " ".join(" ".join(texts).split()).lower()
    return all(
        any(name in WORDS and WORDS[name].lower() in everything for name in names(part))
        for part in expression.split(" AND ")
    )


def main() -> None:
    target, output = sys.argv[1], Path(sys.argv[2])
    output.mkdir(parents=True, exist_ok=True)

    users: dict[str, list[str]] = {}
    summary, missing = [], []
    for package in compiled_packages(target):
        name = f"{package['name']} {package['version']}"
        summary.append(f"{name} : {package['license']} - {package['repository'] or 'crates.io'}")
        texts = license_texts(package)
        if not is_complete(package["license"] or "", texts):
            missing.append(summary[-1])
        for text in texts:
            users.setdefault(text, []).append(name)
    if missing:
        sys.exit("No license text for:\n" + "\n".join(missing))

    line = "=" * 80
    parts = [
        "Steam Voucher Helper contains the following libraries and fonts.\n"
        "The license of Rust and of its standard library is in RUST.html, and the one of\n"
        "the C runtime that comes with the compiler is in MINGW-W64.txt.",
        "\n".join(summary),
    ]
    parts += [f"{line}\n{', '.join(names)}\n{line}\n\n{text}" for text, names in users.items()]
    (output / "LIBRARIES.txt").write_text("\n\n".join(parts) + "\n", encoding="utf-8")

    sysroot = subprocess.run(["rustc", "--print=sysroot"], check=True, stdout=subprocess.PIPE, text=True)
    rust = Path(sysroot.stdout.strip()) / "share/doc/rust/COPYRIGHT-library.html"
    shutil.copy(rust, output / "RUST.html")
    shutil.copy(MINGW, output / "MINGW-W64.txt")
    print(f"{len(summary)} libraries, {len(users)} different texts")


if __name__ == "__main__":
    main()
