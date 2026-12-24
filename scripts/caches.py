#!/usr/bin/env python3
"""What building and testing leave behind, in every work tree of this project.

    python3 scripts/caches.py            show it, change nothing
    python3 scripts/caches.py --trim     here: old results of our own code
    python3 scripts/caches.py --clean    here: everything that can be made again

Only the work tree this file lies in is ever cleaned. Another one may belong to
a conversation that is building right now. Settings, commits and changes are
never touched.
"""

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OWN = ("owo-git-domain", "owo-git-engine", "owo-git-agent")
# The checks for the other systems, and the pictures of tests that failed.
TRIM = ("target/x86_64-pc-windows-msvc", "target/aarch64-apple-darwin", "target/debug/incremental",
        "web/test-results", "web/playwright-report")
MADE = ("target", "web/node_modules", "web/dist", "web/test-results", "web/playwright-report",
        "desktop/node_modules", "desktop/dist", "desktop/dist-tests", "desktop/out", "desktop/assets")


def size(path: Path) -> int:
    """Bytes on the disk. A file with several names counts once."""
    seen: set[int] = set()
    total = 0
    for folder, _, files in os.walk(path):
        for name in files:
            try:
                facts = os.lstat(os.path.join(folder, name))
            except OSError:
                continue  # A build that runs removes files meanwhile.
            if facts.st_nlink > 1:
                if facts.st_ino in seen:
                    continue
                seen.add(facts.st_ino)
            total += getattr(facts, "st_blocks", 0) * 512 or facts.st_size
    return total


def git(*words: str, at: Path = ROOT) -> str:
    done = subprocess.run(["git", *words], cwd=at, capture_output=True, text=True, encoding="utf-8", check=True)
    return done.stdout


def work_trees() -> list[tuple[Path, str]]:
    found = []
    for block in git("worktree", "list", "--porcelain").split("\n\n"):
        facts = dict(line.split(" ", 1) for line in block.splitlines() if " " in line)
        if "worktree" in facts:
            branch = facts.get("branch", "no branch").removeprefix("refs/heads/")
            found.append((Path(facts["worktree"]), branch))
    return found


def show() -> None:
    merged = set(git("branch", "--merged", "main", "--format=%(refname:short)").split())
    for tree, branch in work_trees():
        parts = [(size(tree / name), name) for name in MADE if (tree / name).is_dir()]
        state = "merged" if branch in merged and branch != "main" else ""
        if git("status", "--porcelain", at=tree).strip():
            state = "has changes"
        print(f"{sum(part for part, _ in parts) / 1e9:6.1f} GB  {tree}  [{branch}] {state}".rstrip())
        for part, name in sorted(parts, reverse=True)[:3]:
            print(f"{part / 1e9:10.1f} GB  {name}")
    print(f"{shutil.disk_usage(ROOT).free / 1e9:6.1f} GB  free on this disk")


def remove(names: tuple[str, ...]) -> None:
    for name in names:
        path = ROOT / name
        # A link could lead anywhere, for example to a cache that others use.
        if path.is_symlink():
            print(f"left alone, it is a link: {name}")
        elif path.is_dir():
            shutil.rmtree(path)


def main() -> int:
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    what = options.add_mutually_exclusive_group()
    what.add_argument("--trim", action="store_true")
    what.add_argument("--clean", action="store_true")
    args = options.parse_args()
    if not args.trim and not args.clean:
        show()
        return 0
    before = shutil.disk_usage(ROOT).free
    if args.trim:
        remove(TRIM)
        if (ROOT / "target").is_dir():
            packages = [word for name in OWN for word in ("-p", name)]
            subprocess.run(["cargo", "clean", "--quiet", *packages], cwd=ROOT, check=True)
    else:
        remove(MADE)
    print(f"{(shutil.disk_usage(ROOT).free - before) / 1e9:.1f} GB are free again in {ROOT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
