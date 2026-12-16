#!/usr/bin/env bash
# Opens Pult full screen in Chrome/Chromium kiosk mode on a touchscreen
# (Linux or macOS). No address bar, no pinch zoom, no swipe back, no crash
# bubbles. Leave with Alt+F4 (Cmd+Q on macOS).
#
#   scripts/kiosk.sh                       http://localhost:7400
#   scripts/kiosk.sh http://192.168.1.20:7400
#
# PULT_CHROME=/path/to/chrome picks the browser. The profile lives in
# ~/.config/pult-kiosk (separate from your own browsing), so the flags apply
# even while another Chrome window is open.
#
# On a Mac with a touchscreen driven by scripts/touch-mac.swift, Chrome opens a
# DevTools port (this computer only) through which the driver sends touches.
# PULT_KIOSK_POSITION=1470,0 opens the window on the screen at that position.
#
# For a show machine also: turn off screen blanking / sleep in the OS
# settings, and map the touchscreen to the right monitor on X11
# (xinput map-to-output "<touch device>" <output>).
set -euo pipefail

url="${1:-http://localhost:7400}"
profile="${PULT_KIOSK_PROFILE:-$HOME/.config/pult-kiosk}"

find_chrome() {
  if [[ -n "${PULT_CHROME:-}" ]]; then echo "$PULT_CHROME"; return; fi
  for c in google-chrome google-chrome-stable chromium chromium-browser microsoft-edge; do
    command -v "$c" >/dev/null && { command -v "$c"; return; }
  done
  for c in "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
           "/Applications/Chromium.app/Contents/MacOS/Chromium"; do
    [[ -x "$c" ]] && { echo "$c"; return; }
  done
  echo "kiosk.sh: no Chrome or Chromium found; set PULT_CHROME" >&2
  exit 1
}
chrome="$(find_chrome)"

flags=(
  --kiosk "--app=$url"
  "--user-data-dir=$profile"
  --no-first-run --no-default-browser-check
  --disable-pinch
  --overscroll-history-navigation=0
  --noerrdialogs --disable-session-crashed-bubble --disable-infobars
  --disable-features=Translate,TouchpadOverscrollHistoryNavigation
  --check-for-update-interval=31536000
)
# A tablet-style URL on the LAN (not localhost) is not a secure context;
# this makes wake lock work for it on this machine without https.
case "$url" in
  http://localhost*|http://127.0.0.1*|https://*) ;;
  http://*) flags+=("--unsafely-treat-insecure-origin-as-secure=${url%/}") ;;
esac
# Native touch under Wayland.
if [[ "$(uname)" == Linux && -n "${WAYLAND_DISPLAY:-}" ]]; then
  flags+=(--ozone-platform=wayland)
fi
if [[ "$(uname)" == Darwin ]]; then
  flags+=(--remote-debugging-port=0 --remote-debugging-address=127.0.0.1)
fi
if [[ -n "${PULT_KIOSK_POSITION:-}" ]]; then
  flags+=("--window-position=$PULT_KIOSK_POSITION")
fi

exec "$chrome" "${flags[@]}"
