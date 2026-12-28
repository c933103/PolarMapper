#!/usr/bin/env python3
"""Fail closed on inconsistent first-party licensing in source, staging or ZIPs.

Python 3.11+, standard library only. Third-party notices retain their own terms.
"""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys
import tomllib
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
NAME = "Polar Mapper Community License 1.1"
ID = "LicenseRef-PolarMapper-Community-1.1"
ATTRIBUTION = "Copyright (c) 2026 Polar Mapper contributors."
# Fingerprint of the approved complete 1.1 terms, normalized to LF.
# Changing the licence version requires explicit review and a new fingerprint.
LICENSE_SHA256 = "b0c44c2371fb59f99c503824b0f151488c7ec52325b63b7347da23d789e37f5f"
LEGACY = re.compile(r"\bMIT\b|\bOREV\b|\bApache(?:[- ]2\.0| License)\b|\bLicenseRef-(?!PolarMapper-Community-1\.1\b)[\w.-]+", re.I)
SPDX = re.compile(r"SPDX-License-Identifier:\s*([A-Za-z0-9.+-]+)", re.I)
OPEN_SOURCE = re.compile(r"\b(?:open[- ]source|OSI[- ]approved)\b", re.I)
THIRD_PARTY_LINES = {
    "- PROJ, MIT: <https://proj.org/> — independent reference coordinates generated with pyproj.",
    "The qrcode crate 0.14.1 generates matrices locally with default features disabled. The included notices cover both MIT and Apache-2.0 licenses. This package includes no Discord client or bot.",
}
# Only these literal fixture/implementation files contain deliberate bad examples.
SELF = {"tools/check_license.py", "tools/test_check_license.py"}
BINARY = {".jpg", ".jpeg", ".png", ".tif", ".tiff", ".ttf", ".otf", ".npz", ".exe", ".dll", ".ico", ".webp"}
PACKAGE_FILES = {
    "LICENSE": "LICENSE", "NOTICE": "NOTICE", "README.md": "README.md",
    "RELEASE.md": "RELEASE.md", "IMAGERY.md": "IMAGERY.md",
    "DATA-RIGHTS.txt": "DATA-RIGHTS.txt", "THIRD-PARTY.md": "THIRD-PARTY.md",
    "ADDITIONAL-DEPENDENCIES.txt": "ADDITIONAL-DEPENDENCIES.txt",
    "DEPENDENCIES.txt": "DEPENDENCIES.txt", "SOURCES.md": "SOURCES.md",
    "ONLINE.md": "ONLINE.md", "TEST-REPORT.txt": "TEST-REPORT.txt",
    "source-index.csv": "source-index.csv",
    "NotoSansJP-OFL.txt": "assets/fonts/NotoSansJP-OFL.txt",
    "North-Pole.osm": "assets/North-Pole.osm", "South-Pole.osm": "assets/South-Pole.osm",
    **{f: "assets/reference/" + f for f in ("catalog.json", "registration.json",
        "archive-manifest.json", "archive-registration.json", "extra-photos.json", "supplement.json")},
}


def binary(path: str) -> bool:
    return PurePosixPath(path).suffix.lower() in BINARY or bool(re.search(r"\.tif\.\d+$", path, re.I))


def decoded(data: bytes) -> str:
    return data.decode("utf-8-sig").replace("\r\n", "\n").replace("\r", "\n")


def check_text(path: str, data: bytes) -> list[str]:
    """Review notices strictly; permit known, scoped third-party statements."""
    if binary(path) or path in SELF or path.startswith("auth-browser/"):
        return []
    try:
        text = decoded(data)
    except UnicodeError:
        return [f"{path}: unexpected non-UTF-8 file; classify before distribution"]
    if path == "LICENSE":
        if hashlib.sha256(text.encode()).hexdigest() != LICENSE_SHA256:
            return [f"{path}: approved complete licence 1.1 fingerprint mismatch"]
        return []
    if path in ("DEPENDENCIES.txt","ADDITIONAL-DEPENDENCIES.txt"):
        # This file is the third-party crate notice inventory, not a project grant.
        if not text.startswith("=" * 70 + "\n") or "https://crates.io/crates/" not in text:
            return [f"{path}: not a recognized crate notice inventory"]
        if re.search(r"\bpolar[ -]?mapper\b|\bOREV\b", text, re.I):
            return [f"{path}: first-party identity in third-party notice inventory; review"]
        return []
    if path in ("NotoSansJP-OFL.txt", "assets/fonts/NotoSansJP-OFL.txt"):
        if "SIL OPEN FONT LICENSE Version 1.1" not in text or re.search(r"\bpolar[ -]?mapper\b|\bOREV\b", text, re.I):
            return [f"{path}: font licence missing or improperly relabelled"]
        return []
    errors = []
    for number, line in enumerate(text.splitlines(), 1):
        if path == "THIRD-PARTY.md" and line in THIRD_PARTY_LINES:
            continue
        if LEGACY.search(line):
            errors.append(f"{path}:{number}: obsolete/ambiguous licence reference (review third-party exceptions explicitly)")
        if any(m.group(1) != ID for m in SPDX.finditer(line)):
            errors.append(f"{path}:{number}: unexpected SPDX declaration")
        if OPEN_SOURCE.search(line) and re.search(r"\b(?:Polar Mapper|editor|project|first.party|our code)\b", line, re.I):
            errors.append(f"{path}:{number}: misleading first-party open-source claim")
        if re.search(r"Copyright.*@", line, re.I):
            errors.append(f"{path}:{number}: identifying first-party copyright attribution")
    return errors


def require_text(files: dict[str, bytes], path: str, terms: tuple[str, ...]) -> list[str]:
    if path not in files:
        return [f"{path}: required licence/scope file missing"]
    try:
        text = decoded(files[path])
    except UnicodeError:
        return [f"{path}: invalid text"]
    return [f"{path}: missing required scope marker {term!r}" for term in terms if term not in text]


def check_scope(files: dict[str, bytes], *, source: bool) -> list[str]:
    required = {
        "LICENSE": ("POLAR MAPPER COMMUNITY LICENSE", ID, ATTRIBUTION, "SCHEDULE A"),
        "NOTICE": (NAME, ID, ATTRIBUTION, "earlier prototype", "OSM data", "third-party"),
        "README.md": (NAME, "DATA-RIGHTS.txt"),
        "IMAGERY.md": (NAME, "NOTICE", "NASA", "NSIDC"),
        "RELEASE.md": (NAME, "OSM", "third-party"),
        "DATA-RIGHTS.txt": ("OpenStreetMap contributors", "ODbL 1.0", "Contributor Terms", "NASA NSIDC",
                            "Antarctic Treaty Secretariat", "CC BY 4.0", "ATCM40_att015_e.pdf",
                            "ATCM40_att016_e.pdf", "https://creativecommons.org/licenses/by/4.0/",
                            "Please do not trace"),
        "THIRD-PARTY.md": (NAME, "Open Database License 1.0", "Noto Sans JP"),
        "DEPENDENCIES.txt": ("https://crates.io/crates/",),
    }
    if source:
        required.update({
            "reference/README-v2.md": (NAME, "../LICENSE", "../NOTICE"),
            "reference/polar-mapper.html": (ID, "../LICENSE", "../NOTICE"),
            "src/provenance.rs": (NAME, "LICENSE and NOTICE"),
            "assets/fonts/NotoSansJP-OFL.txt": ("SIL OPEN FONT LICENSE Version 1.1",),
        })
    else:
        required["NotoSansJP-OFL.txt"] = ("SIL OPEN FONT LICENSE Version 1.1",)
    errors = [e for p, terms in required.items() for e in require_text(files, p, terms)]
    if source:
        try:
            package = tomllib.loads(decoded(files["Cargo.toml"]))["package"]
            if package.get("license-file") != "LICENSE" or "license" in package:
                errors.append("Cargo.toml: use only license-file = \"LICENSE\" for custom licence")
            if package.get("name") != "polar-mapper":
                errors.append("Cargo.toml: unexpected package identity")
        except (KeyError, ValueError, UnicodeError) as exc:
            errors.append(f"Cargo.toml: invalid package metadata: {exc}")
    return errors


def generated_release_output(path: str) -> bool:
    # Used only for an exported source tree without Git's tracked-file inventory.
    # Git checkouts honour .gitignore for untracked files, but tracked archives
    # still require explicit classification rather than being silently skipped.
    return path == "SHA256SUMS.txt" or bool(re.fullmatch(r"PolarMapper-[^/]+-Windows-x64\.zip", path))


def source_files(root: Path) -> dict[str, bytes]:
    if (root / ".git").exists():
        raw = subprocess.check_output(["git", "-C", str(root), "ls-files", "-z", "--cached", "--others", "--exclude-standard"])
        names = sorted(set(raw.decode("utf-8").split("\0")) - {""})
    else:
        names = sorted(p.relative_to(root).as_posix() for p in root.rglob("*") if p.is_file()
                       and not set(p.relative_to(root).parts[:-1]) & {".git", "target", "dist", "__pycache__", ".venv"})
        names = [n for n in names if not generated_release_output(n)]
    return {n: (root / n).read_bytes() for n in names if not binary(n)}


def package_files(path: Path) -> tuple[dict[str, bytes], set[str]]:
    files: dict[str, bytes] = {}
    names: set[str] = set()
    seen: set[str] = set()

    def record(name: str) -> None:
        p = PurePosixPath(name)
        if p.is_absolute() or ".." in p.parts or "\\" in name or ":" in name or name.casefold() in seen:
            raise ValueError(f"unsafe or duplicate package member: {name}")
        seen.add(name.casefold())
        names.add(name)

    if path.is_dir():
        for f in path.rglob("*"):
            if f.is_file():
                name = f.relative_to(path).as_posix()
                record(name)
                if not binary(name) and not name.startswith("auth-browser/"):
                    files[name] = f.read_bytes()
    else:
        with ZipFile(path) as z:
            for info in z.infolist():
                if not info.is_dir():
                    record(info.filename)
                    if not binary(info.filename) and not info.filename.startswith("auth-browser/"):
                        files[info.filename] = z.read(info)
    return files, names


def check_source(root: Path) -> list[str]:
    files = source_files(root)
    return check_scope(files, source=True) + [e for n, b in files.items() for e in check_text(n, b)]


def check_executable(stream) -> list[str]:
    # Targeted in-binary UI check, not a substitute for dependency auditing.
    # Do not reject bare MIT strings: the embedded Hack font has those notices.
    terms = (NAME, "OREV Community License", "LicenseRef-OREV",
             "The editor's MIT license covers its code.", "Polar Mapper code is MIT licensed")
    needles = {term: (term.encode(), term.encode("utf-16le")) for term in terms}
    found: set[str] = set()
    tail = b""
    while chunk := stream.read(1024 * 1024):
        data = tail + chunk
        for term, spellings in needles.items():
            if any(spelling in data for spelling in spellings):
                found.add(term)
        tail = data[-512:]
    return ([f"executable: missing first-party licence label {NAME}"] if NAME not in found else []) + [
        f"executable: obsolete first-party licence label {term}" for term in sorted(found - {NAME})
    ]


def check_package(root: Path, path: Path) -> list[str]:
    files, names = package_files(path)
    errors = check_scope(files, source=False) + [e for n, b in files.items() for e in check_text(n, b)]
    if "PolarMapper-x64.exe" not in names:
        errors.append("package: editor executable missing")
    elif path.is_dir():
        with (path / "PolarMapper-x64.exe").open("rb") as stream:
            errors += check_executable(stream)
    else:
        with ZipFile(path) as zip_file, zip_file.open("PolarMapper-x64.exe") as stream:
            errors += check_executable(stream)
    for name, source in PACKAGE_FILES.items():
        if name not in files:
            errors.append(f"package: missing {name}")
        elif files[name] != (root / source).read_bytes():
            errors.append(f"package: {name} differs from the exact source revision")
    if any(n.startswith("auth-browser/") for n in names) and "auth-browser/POLAR-BROWSER-PROVENANCE.txt" not in names:
        errors.append("package: optional browser provenance missing")
    return errors


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT, help="exact source checkout")
    parser.add_argument("--package", type=Path, help="staging directory or ZIP; compare against source")
    args = parser.parse_args()
    try:
        errors = check_source(args.root)
        if args.package:
            errors += check_package(args.root, args.package)
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        errors = [str(exc)]
    for error in errors:
        print(error, file=sys.stderr)
    if errors:
        return 1
    print("Licence consistency passed: source" + (f" and {args.package}" if args.package else ""))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
