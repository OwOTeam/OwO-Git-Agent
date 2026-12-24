#!/usr/bin/env bash
# Signs a draft release on the computer of the owner. Installed programs only
# update themselves to a version that is signed. See docs/adr/0022-*.md.
#   scripts/sign_release.sh --new-key   once: makes the pair of keys
#   scripts/sign_release.sh v0.2.0      for every release, before it is published
# Needs minisign (Ubuntu: sudo apt install minisign) and gh.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

# Never inside of the repository. Keep a copy somewhere else as well: without
# it, everybody has to install the next version by hand.
secret="${OWO_SIGNING_KEY:-$HOME/.config/owo-release/git-agent.key}"
public=crates/engine/src/update/release.pub

need() {
  command -v "$1" > /dev/null || { echo "Please install $1 first." >&2; exit 1; }
}

case "${1:-}" in
  --new-key)
    need minisign
    if [[ -e "$secret" ]]; then
      echo "There is a key already: $secret" >&2
      exit 1
    fi
    mkdir -p "$(dirname "$secret")"
    chmod 700 "$(dirname "$secret")"
    # It asks for a passphrase, which is not stored anywhere.
    minisign -G -f -p "$public" -s "$secret"
    chmod 600 "$secret"
    echo
    echo "Secret half: $secret. Make a copy of it and keep the passphrase."
    echo "Public half: $public. Commit it: versions built from now on know it."
    ;;
  v[0-9]*)
    need minisign
    need gh
    tag="$1"
    if [[ "$(gh release view "$tag" --json isDraft --jq .isDraft)" != true ]]; then
      echo "$tag is not a draft. What is published stays as it is." >&2
      exit 1
    fi
    folder="$(mktemp -d)"
    trap 'rm -rf "$folder"' EXIT
    gh release download "$tag" --dir "$folder" --pattern 'owo-git-agent-*' --pattern SHA256SUMS
    rm -f "$folder"/*.minisig
    (cd "$folder" && sha256sum --check SHA256SUMS)
    # The names go into the signatures, so that no archive can pass for another.
    (cd "$folder" && minisign -S -s "$secret" -m owo-git-agent-*)
    for archive in "$folder"/owo-git-agent-*; do
      [[ "$archive" == *.minisig ]] || minisign -V -q -p "$public" -m "$archive"
    done
    gh release upload "$tag" "$folder"/*.minisig --clobber
    echo "Signed. Now read the draft and publish it:"
    gh release view "$tag" --json url --jq .url
    ;;
  *)
    sed -n '2,6s/^# \{0,1\}//p' "${BASH_SOURCE[0]}"
    exit 2
    ;;
esac
