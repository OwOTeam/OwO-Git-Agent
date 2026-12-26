#!/usr/bin/env bash
# Builds OwO! Git Agent and installs it for the current user, on Linux and macOS.
# Run it again to update: a program that runs is started again as the new version.
#   scripts/setup.sh              build and install
#   scripts/setup.sh --no-window  without the desktop window (a download of about 120 MB);
#                                 the installed browser shows the interface then
#   scripts/setup.sh --force      also if something is unfinished in the program that runs
#   scripts/setup.sh --remove     take the program away; settings and projects stay
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
# rustup does not always add this folder to PATH.
if ! command -v cargo > /dev/null && [[ -f "$HOME/.cargo/env" ]]; then . "$HOME/.cargo/env"; fi

own_window=1 remove=0
options=()
for word in "$@"; do case "$word" in
  --no-window) own_window=0 ;;
  --force) options+=(--force) ;;
  --remove) remove=1 ;;
  *)
    sed -n '2,9s/^# \{0,1\}//p' "${BASH_SOURCE[0]}" >&2
    exit 2
    ;;
esac; done
# Bash 3.2 of macOS calls an empty list unset, hence the long way to write it.
if [[ $remove == 1 ]]; then
  if [[ "$(uname)" == Darwin ]]; then
    program="$HOME/Applications/OwO! Git Agent (Community).app/Contents/MacOS/owo-git-agent"
  else
    program="$HOME/.local/bin/owo-git-agent"
  fi
  if [[ ! -x "$program" ]]; then
    echo "Not installed: $program"
    exit 0
  fi
  exec "$program" uninstall ${options[@]+"${options[@]}"}
fi

missing=0
# Usage: need <program> <lowest version> <where to get it> <version found>
need() {
  local lowest
  lowest="$(printf '%s\n%s\n' "$2" "${4:-0}" | sort -V | head -n 1)"
  if [[ "$lowest" != "$2" ]]; then
    echo "Needed: $1 $2 or newer, found: ${4:-none}. See $3" >&2
    missing=1
  fi
}
version_of() { "$@" 2> /dev/null | grep -oE '[0-9]+(\.[0-9]+)+' | head -n 1 || true; }
need git 2.45 https://git-scm.com/downloads "$(version_of git --version)"
need node 22 https://nodejs.org "$(version_of node --version)"
need cargo 1.0 https://rustup.rs "$(version_of cargo --version)"
if [[ $missing != 0 ]]; then exit 1; fi

echo "1/4 Building the interface"
npm --prefix web ci --no-fund --no-audit --loglevel=error
npm --prefix web run --silent build > /dev/null
echo "2/4 Building the program (some minutes the first time)"
cargo build --release --locked --quiet
if [[ $own_window == 1 ]]; then
  echo "3/4 Building the desktop window (a download of about 120 MB the first time)"
  if npm --prefix desktop ci --no-fund --no-audit --loglevel=error &&
    npm --prefix desktop run --silent pack > /dev/null; then
    options+=(--shell desktop/out/shell)
  else
    # Everything works without it, only in a window of the browser.
    echo "The desktop window could not be built. The browser is used instead." >&2
  fi
fi
echo "4/4 Installing"
./target/release/owo-git-agent install ${options[@]+"${options[@]}"}
