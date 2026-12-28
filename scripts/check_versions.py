#!/usr/bin/env python3
"""One version everywhere.

    python3 scripts/check_versions.py               compare all places
    python3 scripts/check_versions.py --tag v1.2.3  and the name of a tag
    python3 scripts/check_versions.py --notes       print the notes of this version
    python3 scripts/check_versions.py --name        print its code name
"""

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def text(path: str) -> str:
    return (ROOT / path).read_text(encoding="utf-8")


def first(pattern: str, path: str) -> str:
    found = re.search(pattern, text(path), re.M)
    return found[1] if found else "not found"


def notes(version: str) -> str:
    """The section of the change log for this version."""
    parts = re.split(r"^## ", text("docs/CHANGELOG.md"), flags=re.M)[1:]
    for part in parts:
        if part.startswith(f"[{version}]"):
            return part.split("\n", 1)[1].strip()
    return ""


def main() -> int:
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("--tag")
    options.add_argument("--notes", action="store_true")
    options.add_argument("--name", action="store_true")
    args = options.parse_args()
    # The program takes its version from Cargo.toml, so that one leads.
    version = first(r'^version = "([^"]+)"', "Cargo.toml")
    if args.notes or args.tag:
        section = notes(version)
        if not section:
            print(f"docs/CHANGELOG.md has no section [{version}]", file=sys.stderr)
            return 1
        if args.notes:
            print(section)
            return 0
    lock = json.loads(text("web/package-lock.json"))
    shell = json.loads(text("desktop/package-lock.json"))
    places = {
        "web/package.json": json.loads(text("web/package.json"))["version"],
        "web/package-lock.json": lock["version"],
        "desktop/package.json": json.loads(text("desktop/package.json"))["version"],
        "desktop/package-lock.json": shell["version"],
        "docs/api/openapi.json": json.loads(text("docs/api/openapi.json"))["info"]["version"],
        "skills/work-with-owo-git-agent": first(
            r'^  version: "(\d+\.\d+\.\d+)"$', "skills/work-with-owo-git-agent/SKILL.md"
        ),
        "README.md": first(r"当前版本 (\d+\.\d+\.\d+)", "README.md"),
        "README.en.md": first(r"Current version: (\d+\.\d+\.\d+)", "README.en.md"),
    }
    name = first(r'^pub const CODE_NAME: &str = "([^"]+)"', "crates/domain/src/release.rs")
    shown = json.loads(text("web/package.json"))["codename"]
    if name != shown:
        print(f"web/package.json: {shown}, but crates/domain/src/release.rs says {name}", file=sys.stderr)
        return 1
    if args.name:
        print(name)
        return 0
    if args.tag:
        places["tag"] = args.tag.removeprefix("v")
    wrong = {place: found for place, found in places.items() if found != version}
    for place, found in wrong.items():
        print(f"{place}: {found}, but Cargo.toml says {version}", file=sys.stderr)
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
