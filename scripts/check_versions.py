#!/usr/bin/env python3
"""One version everywhere.

    python3 scripts/check_versions.py               compare all places
    python3 scripts/check_versions.py --tag v1.2.3  and the name of a tag
    python3 scripts/check_versions.py --notes       print the notes of this version
    python3 scripts/check_versions.py --name        print its code name
    python3 scripts/check_versions.py --version     print the Cargo version
"""

import argparse
import json
import re
import sys
from collections.abc import Iterator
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


def installer_issues(version: str) -> Iterator[str]:
    script = text("scripts/windows/setup.iss").lstrip("\ufeff")
    install = "crates/app/src/install/mod.rs"
    shown_name = first(r'^pub const SHOWN: &str = "([^"]+)"', install)
    folder_name = first(r'^pub const NAME: &str = "([^"]+)"', install)
    # Keep version metadata and the asset name on the version supplied to ISCC.
    directives = {
        "AppName": shown_name,
        "AppVersion": "{#AppVersion}",
        "VersionInfoVersion": "{#AppVersion}",
        "OutputBaseFilename": "owo-git-agent-v{#AppVersion}-windows-setup",
        "DefaultDirName": rf"{{localappdata}}\Programs\{folder_name}",
        "PrivilegesRequired": "lowest",
        "Uninstallable": "no",
        "CreateUninstallRegKey": "no",
    }
    setup = script.split("[Setup]", 1)[-1].split("[Languages]", 1)[0]
    for key, wanted in directives.items():
        actual = re.findall(rf"^{key}\s*=\s*(.*?)\s*$", setup, re.I | re.M)
        if actual != [wanted]:
            yield f"{key} must be {wanted}"
    if re.search(r"^PrivilegesRequiredOverridesAllowed\s*=", setup, re.I | re.M):
        yield "the privilege mode must not be overridable"
    if re.search(r"^#define\s+AppVersion\b", script, re.I | re.M):
        yield "AppVersion must come from Cargo.toml"
    compiler = text("scripts/windows/build-setup.ps1")
    if "check_versions.py') --version" not in compiler or '"/DAppVersion=$version"' not in compiler:
        yield "the compiler must receive AppVersion from Cargo.toml"
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        yield f"invalid Cargo version {version!r}"

    key = first(r'^const UNINSTALL_KEY: &str = r"([^"]+)"', "crates/app/src/install/windows.rs")
    if key == "not found" or f"UninstallKey = '{key}';" not in script:
        yield "UninstallKey must match the Windows registration in install/windows.rs"
    if f"InstalledDir = '{directives['DefaultDirName']}';" not in script:
        yield "InstalledDir must match the per-user app folder"

    languages = script.split("[Languages]", 1)[-1].split("[CustomMessages]", 1)[0]
    messages = script.split("[CustomMessages]", 1)[-1].split("[Files]", 1)[0]
    for language, file in [
        ("en", "Default.isl"),
        ("zh", r"Languages\ChineseSimplified.isl"),
        ("de", r"Languages\German.isl"),
    ]:
        expected = f'Name: "{language}"; MessagesFile: "compiler:{file}"'
        if expected not in languages.splitlines():
            yield f"{language} must use {file}"
    used_messages = set(re.findall(r"CustomMessage\('([^']+)'\)", script))
    if not used_messages:
        yield "expected localized installer messages"
    for message in sorted(used_messages):
        translations = []
        for language in ("en", "zh", "de"):
            matches = re.findall(rf"^{language}\.{re.escape(message)}\s*=([^\n]*)", messages, re.M)
            if len(matches) == 1 and matches[0].strip():
                translations.append(matches[0].strip())
            else:
                yield f"{language}.{message} must have one nonempty translation"
        if len(set(translations)) != len(translations):
            yield f"{message} must have distinct translations"


def main() -> int:
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("--tag")
    options.add_argument("--notes", action="store_true")
    options.add_argument("--name", action="store_true")
    options.add_argument("--version", action="store_true")
    args = options.parse_args()
    # The program takes its version from Cargo.toml, so that one leads.
    version = first(r'^version = "([^"]+)"', "Cargo.toml")
    if args.version:
        if not re.fullmatch(r"\d+\.\d+\.\d+", version):
            print(f"Invalid Cargo version {version!r}", file=sys.stderr)
            return 1
        print(version)
        return 0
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
    installer = list(installer_issues(version))
    for issue in installer:
        print(f"scripts/windows/setup.iss: {issue}", file=sys.stderr)
    return 1 if wrong or installer else 0


if __name__ == "__main__":
    sys.exit(main())
