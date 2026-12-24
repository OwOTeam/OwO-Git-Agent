#!/usr/bin/env python3
"""Keeps the classic interface in the style of the skill `ui-ux-design`.

1. Rules that need nothing else: colours only in tokens.css, no coloured bars at
   the edge of boxes, no star as the sign for AI.
2. The values in tokens.css against those of the skill, on computers that have it.
   A difference means that one of the two moved on: update tokens.css, or explain
   the exception in EXCEPTIONS and in docs/DESIGN.md, section 7.3.
"""

import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CLASSIC = ROOT / "web/src/classic"
SKILL = Path(os.environ.get("OWO_UI_SKILL") or Path.home() / ".claude/skills/ui-ux-design") / "assets"

# Names of the skill's library that mean the same as one of ours.
SAME = {
    "--inf": "--color-inference",
    "--inf-soft": "--color-inference-soft",
    "--low": "--shadow-sm",
    "--shadow": "--shadow-lg",
}
# Different on purpose.
EXCEPTIONS = {
    "--sidebar-expanded": "names of projects and what waits there need the room",
    "--font-family-sans": "a Chinese font first would draw quotation marks twice as wide",
    "--font-family-mono": "the same",
    "--color-focus-ring-outer": "not used",
    "--shadow-sm": None,
    "--shadow-lg": None,
}
COMMENT = re.compile(r"/\*.*?\*/", re.S)


def plain(value: str) -> str:
    """The same value looks the same, however it is written."""
    value = re.sub(r"\s+", " ", value.strip().lower())
    value = re.sub(r"\b0(\.\d)", r"\1", value)
    value = re.sub(r"#([\da-f])([\da-f])([\da-f])\b(?![\da-f])", r"#\1\1\2\2\3\3", value)
    # What stands in where a variable is missing does not matter: none is.
    value = re.sub(r"(var\(--[\w-]+), var\([^)]*\)\)", r"\1)", value)
    # Sizes of text follow the setting of the browser here.
    value = re.sub(r"^(\d*\.?\d+)rem$", lambda m: f"{float(m[1]) * 16:g}px", value)
    return value.replace("'", '"')


def values(text: str) -> dict[str, dict[str, str]]:
    """Variables of the light and the dark theme, later ones on top of earlier ones."""
    found: dict[str, dict[str, str]] = {"light": {}, "dark": {}}
    text = COMMENT.sub("", text)
    # What depends on the screen or on settings of the system comes on top.
    text = re.sub(r"@media[^{]*\{(?:[^{}]*\{[^{}]*\})*[^{}]*\}", "", text)
    for selector, body in re.findall(r"([^{}]+)\{([^{}]*)\}", text):
        if "data-product" in selector and ":root" not in selector:
            continue
        theme = "dark" if re.search(r"data-theme=.dark", selector) else "light" if ":root" in selector else None
        if theme:
            found[theme].update({name: plain(value) for name, value in re.findall(r"(--[\w-]+)\s*:\s*([^;]+)", body)})
    return found


def compare() -> list[str]:
    expected: dict[str, dict[str, str]] = {"light": {}, "dark": {}}
    for name in ("tokens.css", "brand.css", "owo.css"):
        for theme, part in values((SKILL / name).read_text(encoding="utf-8")).items():
            expected[theme].update(part)
    own = values((CLASSIC / "styles/tokens.css").read_text(encoding="utf-8"))
    problems = []
    for theme, names in expected.items():
        for name, value in names.items():
            ours = SAME.get(name, name)
            # The library's own names win over the older ones for shadows.
            if name not in SAME and ours in EXCEPTIONS:
                continue
            here = own[theme].get(ours)
            if here is not None and here != value:
                problems.append(f"tokens.css, {theme}: {ours} is {here}, the skill has {value}")
    return problems


def rules() -> list[str]:
    problems = []
    for file in sorted((CLASSIC / "styles").glob("*.css")):
        text = COMMENT.sub(lambda m: "\n" * m[0].count("\n"), file.read_text(encoding="utf-8"))
        for number, line in enumerate(text.split("\n"), 1):
            place = f"{file.relative_to(ROOT)}:{number}"
            if file.name != "tokens.css" and re.search(r"#[\da-fA-F]{3,8}\b|\brgba?\(", line):
                problems.append(f"{place}: a colour belongs into tokens.css")
            if re.search(r"border-(?:inline-start|inline-end|left|right)(?:-width)?:\s*[3-9]px", line):
                problems.append(f"{place}: a coloured bar at the edge of a box")
    for file in sorted(CLASSIC.rglob("*.tsx")):
        if "Sparkles" in file.read_text(encoding="utf-8"):
            problems.append(f"{file.relative_to(ROOT)}: a star says nothing about AI, use the word")
    return problems


def main() -> int:
    problems = rules()
    if (SKILL / "brand.css").exists():
        problems += compare()
    else:
        print("The skill ui-ux-design is not on this computer: values were not compared.")
    for problem in problems:
        print(problem)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
