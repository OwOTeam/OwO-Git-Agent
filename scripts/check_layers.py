#!/usr/bin/env python3
"""Who may use whom, and how long a file may be. See docs/DESIGN.md, section 4."""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAX_LINES = 400
# Generated or copied: length says nothing about them.
LONG_FILES = {"scripts/check_ui.py"}

# May start programs without `hide`, or this list would not be complete.
VISIBLE = {
    "crates/app/src/desktop.rs": "the window itself",
    "crates/app/src/window.rs": "a browser",
    "crates/app/src/launch.rs": "without any console, and it outlives this process",
    "crates/app/src/guard.rs": "shares the console of the agent",
    "crates/app/src/queue.rs": "the user watches it in the terminal",
    "crates/engine/src/queue/signals.rs": "not on Windows",
}

# Folder of the interface -> folders it must not import from.
WEB_RULES = {
    "lib": ["logic", "classic", "glass", "parts", "features"],
    "logic": ["classic", "glass", "parts", "features"],
    "parts": ["logic", "classic", "glass", "features"],
    "features": ["classic", "glass"],
    "classic": ["glass"],
    "glass": ["classic"],
}


def dependencies(crate: str) -> set[str]:
    manifest = (ROOT / "crates" / crate / "Cargo.toml").read_text(encoding="utf-8")
    sections = re.findall(r"^\[(?:target\..*\.)?dependencies\]\n(.*?)(?=^\[|\Z)", manifest, re.M | re.S)
    return {name for section in sections for name in re.findall(r"^([\w-]+)", section, re.M)}


def main() -> int:
    wrong: list[str] = []
    extra = dependencies("domain") - {"serde"}
    if extra:
        wrong.append(f"crates/domain must stay free of {', '.join(sorted(extra))}")
    if "owo-git-app" in dependencies("engine") or "axum" in dependencies("engine"):
        wrong.append("crates/engine must not know the web service")
    for file in (ROOT / "crates/domain/src").rglob("*.rs"):
        # An address by itself contacts nobody.
        text = re.sub(r"\bstd::net::(\{(\s*Ip(v4|v6)?Addr,?\s*)+\}|Ip(v4|v6)?Addr\b)", "", file.read_text(encoding="utf-8"))
        for used in re.findall(r"\bstd::(fs|net|process|env|thread)\b", text):
            wrong.append(f"{file.relative_to(ROOT)} uses std::{used}, but the domain does no input or output")

    # On Windows, every program of the console opens a window otherwise.
    for file in ROOT.glob("crates/*/src/**/*.rs"):
        name = str(file.relative_to(ROOT))
        text = file.read_text(encoding="utf-8").split("#[cfg(all(test")[0].split("#[cfg(test)]")[0]
        if file.name == "tests.rs" or name in VISIBLE:
            continue
        if "Command::new(" in text and "hide(" not in text:
            wrong.append(f"{name} starts a program, but without `hidden::hide`")

    # Windows puts a mark before the real path, and Git does not know it.
    for file in ROOT.glob("crates/engine/src/**/*.rs"):
        if file.name != "true_path.rs" and "canonicalize(" in file.read_text(encoding="utf-8"):
            wrong.append(f"{file.relative_to(ROOT)} has to use `true_path`, not `canonicalize`")

    source = ROOT / "web/src"
    for folder, banned in WEB_RULES.items():
        for file in [*(source / folder).rglob("*.ts"), *(source / folder).rglob("*.tsx")]:
            for target in re.findall(r"(?:from|import\()\s*'(\.[^']+)'", file.read_text(encoding="utf-8")):
                at = (file.parent / target).resolve()
                if at.is_relative_to(source) and at.relative_to(source).parts[0] in banned:
                    wrong.append(f"{file.relative_to(ROOT)} must not import {target}")

    for pattern in ("crates/**/*.rs", "web/src/**/*.ts*", "web/src/**/*.css", "web/e2e/*.ts", "scripts/*"):
        for file in ROOT.glob(pattern):
            name = str(file.relative_to(ROOT))
            if file.is_file() and name not in LONG_FILES:
                lines = len(file.read_text(encoding="utf-8").splitlines())
                if lines > MAX_LINES:
                    wrong.append(f"{name} has {lines} lines, at most {MAX_LINES}: split it")
    print("\n".join(wrong), file=sys.stderr)
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
