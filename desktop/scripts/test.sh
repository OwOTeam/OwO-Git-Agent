#!/usr/bin/env bash
# Tests the real window on a screen that nobody sees, so that no window jumps up
# while somebody works. Needs GNOME Shell or Xvfb; downloads nothing if Electron
# is already in the cache.
#   desktop/scripts/test.sh                      every test of the window
#   desktop/scripts/test.sh -g "there is one"    some of them, options of Playwright
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
[[ "$(uname)" == Linux ]] || { echo "Only for Linux. See desktop/README.md." >&2; exit 2; }
[[ -x target/debug/owo-git-agent ]] || { echo "Build first: cargo build" >&2; exit 2; }

export OWO_SHELL_TEST=1
[[ -d desktop/node_modules ]] || npm --prefix desktop ci --no-fund --no-audit --loglevel=error
electron=desktop/node_modules/electron
if [[ ! -x $electron/dist/electron ]]; then
  # 275 MB that can be unpacked again at any time: in memory, if /tmp is there.
  if [[ "$(findmnt -n -o FSTYPE /tmp)" == tmpfs && ( -L $electron/dist || ! -e $electron/dist ) ]]; then
    unpacked="/tmp/owo-electron-$(node -p "require('./$electron/package.json').version")"
    mkdir -p "$unpacked"
    ln -sfn "$unpacked" $electron/dist
  fi
  (cd desktop && npx install-electron)
fi
npm --prefix desktop run --silent build
# A folder of its own for the results: Playwright empties it at the start, also
# while the other browser tests still write into theirs.
results="${TMPDIR:-/tmp}/owo-window-results"
tests=(npm --prefix web run --silent e2e -- e2e/electron.spec.ts --project glass --workers 1 --reporter line --output "$results" "$@")

if command -v xvfb-run > /dev/null; then
  exec xvfb-run -a "${tests[@]}"
fi
for needed in gnome-shell dbus-run-session; do
  command -v "$needed" > /dev/null || { echo "Install xvfb, or GNOME Shell with dbus-run-session." >&2; exit 2; }
done

# Everything the desktop writes down goes here, and nothing reaches the session
# of the user. In memory where possible.
room="$(mktemp -d "${TMPDIR:-/tmp}/owo-screen-XXXXXX")"
# Never into anything that is mounted there.
trap 'rm -rf --one-file-system -- "$room"' EXIT
export ROOM="$room" SCREEN="owo-test"
mkdir -p "$room"/{config,data,cache,state}
# A bus that starts nothing by itself. The usual one brings the calendar, the
# accounts, the keyring and services that mount folders.
cat > "$room/bus.conf" << BUS
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
  "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:dir=$room</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
BUS
# Set before the bus starts, because it hands them to whatever it starts.
env -u DISPLAY -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS \
  XDG_RUNTIME_DIR="$room" XDG_CONFIG_HOME="$room/config" XDG_DATA_HOME="$room/data" \
  XDG_CACHE_HOME="$room/cache" XDG_STATE_HOME="$room/state" GSETTINGS_BACKEND=memory \
  dbus-run-session --config-file="$room/bus.conf" -- bash -c '
    gnome-shell --headless --no-x11 --wayland-display="$SCREEN" --virtual-monitor 1360x900 > "$ROOM/screen.log" 2>&1 &
    screen=$!
    trap "kill $screen 2> /dev/null; wait $screen 2> /dev/null" EXIT
    for _ in $(seq 60); do
      [[ -S "$ROOM/$SCREEN" ]] && break
      kill -0 "$screen" 2> /dev/null || break
      sleep 0.25
    done
    [[ -S "$ROOM/$SCREEN" ]] || { echo "The screen did not start:"; tail -n 20 "$ROOM/screen.log"; exit 1; } >&3
    # The socket is there a moment before windows can open.
    sleep 1
    WAYLAND_DISPLAY="$SCREEN" "$@" >&3 2>&1
  ' screen "${tests[@]}" 3>&1 > /dev/null 2>&1
