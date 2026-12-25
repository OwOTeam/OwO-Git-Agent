#!/usr/bin/env python3
"""Merges the description of the API and the translations by their keys.

Several branches add to these files at once. Line by line, that looks like a
conflict every time. Put this in front of the command of Git:

  python3 scripts/merge_json.py git rebase main
  python3 scripts/merge_json.py git rebase --continue

It changes no setting: it only counts for this one command. If both sides
changed the same value in different ways, nothing is guessed: the file gets the
usual conflict marks and Git stops.
"""
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile

GONE = object()


class Clash(Exception):
    pass


def merge(base, ours, theirs, at="$"):
    if ours == theirs or theirs == base:
        return ours
    if ours == base:
        return theirs
    if isinstance(ours, dict) and isinstance(theirs, dict):
        old = base if isinstance(base, dict) else {}
        merged = {}
        for key in order(list(ours), list(theirs)):
            value = merge(old.get(key, GONE), ours.get(key, GONE), theirs.get(key, GONE), f"{at}.{key}")
            if value is not GONE:
                merged[key] = value
        return merged
    if isinstance(ours, list) and isinstance(theirs, list) and isinstance(base, list):
        # Lists of names, such as `required`: what one side added or removed.
        if all(isinstance(one, str) for one in base + ours + theirs):
            kept = [one for one in ours if one in theirs or one not in base]
            return kept + [one for one in theirs if one not in base and one not in ours]
    raise Clash(at)


def order(ours, theirs):
    """Ours, and each new one of theirs behind the one it follows there."""
    result = list(ours)
    for at, key in enumerate(theirs):
        if key in result:
            continue
        before = next((one for one in reversed(theirs[:at]) if one in result), None)
        result.insert(result.index(before) + 1 if before is not None else 0, key)
    return result


def pairs(items):
    keys = [key for key, _ in items]
    if len(keys) != len(set(keys)):
        raise ValueError("the same key twice")
    return dict(items)


FILES = ["docs/api/openapi.json", "web/src/i18n/*.json"]


def git(command):
    """Runs Git, which calls this script again for each of the files."""
    driver = f"{shlex.quote(sys.executable)} {shlex.quote(os.path.abspath(__file__))} %O %A %B"
    with tempfile.TemporaryDirectory() as folder:
        attributes = f"{folder}/attributes"
        with open(attributes, "w", encoding="utf-8") as file:
            file.writelines(f"{name} merge=json\n" for name in FILES)
        own = {"core.attributesFile": attributes, "merge.json.name": "json", "merge.json.driver": driver}
        options = [word for name, value in own.items() for word in ("-c", f"{name}={value}")]
        return subprocess.run(["git", *options, *command]).returncode


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    if sys.argv[1] == "git":
        sys.exit(git(sys.argv[2:]))
    names = sys.argv[1:4]
    try:
        texts = [open(name, encoding="utf-8").read() for name in names]
        base, ours, theirs = (json.loads(text, object_pairs_hook=pairs) for text in texts)
        indent = len(re.search(r"\n( +)", texts[1])[1])
        write = lambda value: json.dumps(value, indent=indent, ensure_ascii=False) + "\n"
        if write(ours) != texts[1] or write(theirs) != texts[2]:
            raise ValueError("it is written in another way than this writes it")
        done = write(merge(base, ours, theirs))
    except (Clash, ValueError, TypeError) as error:
        print(f"merge_json: both sides changed it: {error}", file=sys.stderr)
        sys.exit(subprocess.run(["git", "merge-file", names[1], names[0], names[2]]).returncode and 1)
    open(names[1], "w", encoding="utf-8").write(done)


main()
