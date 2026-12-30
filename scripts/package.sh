#!/usr/bin/env bash
# Puts everything a download contains into one folder. Both the release and the
# package for trying a version use it, so what was tried is what is published.
# On Windows, build-setup.ps1 takes its payload from this folder too.
#   scripts/package.sh <folder to make> <folder with the built program>
# Build the program and `desktop/out/shell` first.
set -euo pipefail
folder="$1" built="$2"
cd "$(dirname "$0")/.."

mkdir -p "$folder"
cp README.md README.en.md LICENSE NOTICE docs/CHANGELOG.md docs/THIRD_PARTY.md "$folder/"
# By the real names: Bash on Windows also finds the `.exe` without its ending.
# The one with `start` is only for Windows (`crates/app/src/bin`).
find "$built" -maxdepth 1 \( -name owo-git-agent -o -name owo-git-agent.exe -o -name owo-git-agent-start.exe \) \
  -exec cp {} "$folder/" \;
[[ -n "$(find "$folder" -maxdepth 1 -name 'owo-git-agent*')" ]] || { echo "No program in $built" >&2; exit 1; }
# Links inside of the bundle for macOS have to stay links.
cp -a desktop/out/shell "$folder/window"
