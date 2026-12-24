#!/usr/bin/env python3
"""Writes the list of third-party software for the page "About".

    python3 scripts/third_party.py           # after a dependency changed
    python3 scripts/third_party.py --check   # fails if the list is out of date
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIST = ROOT / "web/src/lib/third-party.json"


def read(path):
    return json.loads((ROOT / path).read_text(encoding="utf8"))


def address(text):
    """The page of a repository. Package managers write it in many ways."""
    if isinstance(text, dict):
        text = text.get("url")
    if not text:
        return None
    text = re.sub(r"^(git\+|git://|git@github\.com:|ssh://git@)", "", text)
    text = re.sub(r"^github:|^(?=[\w.-]+/[\w.-]+$)", "https://github.com/", text)
    if not re.match(r"https?://", text):
        text = "https://" + text if text.startswith("github.com/") else "https://github.com/" + text
    return re.sub(r"\.git(?=$|/|#)", "", text.replace("http://", "https://"))


def crates():
    command = ["cargo", "metadata", "--format-version", "1", "--locked"]
    data = json.loads(subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout)
    packages = {package["id"]: package for package in data["packages"]}
    nodes = {node["id"]: node for node in data["resolve"]["nodes"]}

    def uses(id, kinds):
        """What is part of the program. Tools for tests are not."""
        for dep in nodes[id]["deps"]:
            if any(kind["kind"] in kinds for kind in dep["dep_kinds"]):
                yield dep["pkg"]

    own = set(data["workspace_members"])
    direct = {used for id in own for used in uses(id, (None,))} - own
    found, waiting = set(), list(direct)
    while waiting:
        id = waiting.pop()
        if id not in found:
            found.add(id)
            waiting.extend(uses(id, (None,)))
    for id in found:
        package = packages[id]
        yield id in direct, {
            "name": package["name"],
            "version": package["version"],
            "license": (package["license"] or "").replace("/", " OR ").replace("  ", " "),
            "url": address(package["repository"]) or f"https://crates.io/crates/{package['name']}",
            "part": "service",
        }


def npm(old):
    wanted = read("web/package.json")["dependencies"]
    for place, package in read("web/package-lock.json")["packages"].items():
        if not place or package.get("dev"):
            continue
        name = place.split("node_modules/")[-1]
        yield name in wanted, described(name, package, "web/" + place, old, "interface")


def described(name, package, place, old, part):
    file = ROOT / place / "package.json"
    if file.is_file():
        url = address(json.loads(file.read_text(encoding="utf8")).get("repository"))
    else:
        # Not installed here, as in a check without the browser parts.
        url = old.get(name)
    url = url or f"https://www.npmjs.com/package/{name}"
    return {"name": name, "version": package["version"], "license": package["license"], "url": url, "part": part}


def main():
    before = json.loads(LIST.read_text(encoding="utf8")) if LIST.is_file() else {"direct": [], "indirect": []}
    old = {item["name"]: item["url"] for item in before["direct"] + before["indirect"]}
    lists = {True: [], False: []}
    for direct, item in [*crates(), *npm(old)]:
        if item not in lists[direct]:
            lists[direct].append(item)
    web = read("web/package-lock.json")["packages"]
    window = read("desktop/package-lock.json")["packages"]
    # Not a library, but part of what is installed.
    icons, electron = "node_modules/material-icon-theme", "node_modules/electron"
    lists[True].append(described("material-icon-theme", web[icons], "web/" + icons, old, "interface"))
    lists[True].append(described("electron", window[electron], "desktop/" + electron, old, "window"))
    tools = {name.split("/")[-1]: web[f"node_modules/{name}"]["version"] for name in ("typescript", "vite", "vitest", "@playwright/test")}
    tools["playwright"] = tools.pop("test")
    tools["rust"] = re.search(r'channel = "([^"]+)"', (ROOT / "rust-toolchain.toml").read_text())[1]
    for items in lists.values():
        items.sort(key=lambda item: (item["name"].lower().lstrip("@"), item["version"]))
        missing = [item["name"] for item in items if not item["license"]]
        if missing:
            sys.exit(f"No licence: {', '.join(missing)}")
    now = {"tools": dict(sorted(tools.items())), "direct": lists[True], "indirect": lists[False]}
    if "--check" not in sys.argv:
        LIST.write_text(json.dumps(now, ensure_ascii=False, indent=1) + "\n", encoding="utf8")
        print(f"{len(now['direct'])} direct, {len(now['indirect'])} indirect")
    elif now != before:
        sys.exit("The list of third-party software is out of date: python3 scripts/third_party.py")


if __name__ == "__main__":
    main()
