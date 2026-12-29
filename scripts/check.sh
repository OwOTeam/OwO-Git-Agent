#!/usr/bin/env bash
# Runs every check. Independent ones run side by side.
#   scripts/check.sh          everything
#   scripts/check.sh --quick  without the browser tests
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
[[ -f "$HOME/.cargo/env" ]] && . "$HOME/.cargo/env"

# Whoever works through a gateway has its address here, and the stand-ins for
# Claude Code would seem to use it.
unset ANTHROPIC_BASE_URL

logs="$(mktemp -d)"
# It can also stand in the settings of Claude Code, so nobody reads those.
export CLAUDE_CONFIG_DIR="$logs/claude"
trap 'rm -rf "$logs"' EXIT
failed=0

# Usage: start <name> <command...>
names=() pids=()
start() {
  local name="$1"
  shift
  "$@" > "$logs/$name" 2>&1 &
  names+=("$name") pids+=("$!")
}
finish() {
  for i in "${!pids[@]}"; do
    if wait "${pids[$i]}"; then
      echo "ok      ${names[$i]}"
    else
      echo "FAILED  ${names[$i]}"
      tail -n 60 "$logs/${names[$i]}"
      failed=1
    fi
  done
  names=() pids=()
}

rust() {
  cargo fmt --all --check &&
    cargo clippy --quiet --workspace --all-targets -- -D warnings &&
    cargo test --quiet --workspace &&
    # Compiles for the other systems without linking. Running there is up to CI.
    cargo clippy --quiet --workspace --all-targets \
      --target x86_64-pc-windows-msvc --target aarch64-apple-darwin -- -D warnings
}

# Before the others: two of them read what is installed there.
if [[ ! -d desktop/node_modules ]]; then
  npm --prefix desktop ci --no-fund --no-audit --loglevel=error || exit 1
fi

start rust rust
start third-party python3 scripts/third_party.py --check
start web-types npm --prefix web run --silent typecheck
start web-units npm --prefix web test --silent
# Only its rules. The window itself needs a screen, see desktop/README.md.
start shell bash -c 'npm --prefix desktop run --silent build && npm --prefix desktop test --silent'
start translations python3 scripts/check_i18n.py web/src/i18n --baseline en
start text-length python3 scripts/check_texts.py
start versions python3 scripts/check_versions.py
start layers python3 scripts/check_layers.py
start website bash -c 'node --test website/scripts/*.test.mjs >/dev/null || node --test website/scripts/*.test.mjs'
# The rules for the glass interface: contrast, amount of colour, variables only.
# The card with details floats above everything, as menus do.
start glass-styles python3 scripts/check_ui.py web/src/glass/styles --glass-ok .task-say::before --glass-ok .hover-card --glass-ok .large-view__name --glass-ok .large-view__close --glass-ok .large-view__foot --glass-ok .task-box__ground
# The classic interface against the skill it follows, where that is installed.
start classic-styles python3 scripts/check_classic.py
# The exported conversation belongs to the owner and stays where it was put.
start documents python3 scripts/check_docs_layout.py . --extra-root-allow 2026-12-23-owo-git-manager-需求分析.md
finish

if [[ "${1:-}" != "--quick" && $failed == 0 ]]; then
  # The browser tests use the real program with the interface built in.
  start build bash -c 'npm --prefix web run --silent build && cargo build --quiet'
  finish
  if [[ $failed == 0 ]]; then
    start browser npm --prefix web run --silent e2e -- --reporter=line
    finish
  fi
fi
exit $failed
