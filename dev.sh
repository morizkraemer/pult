#!/usr/bin/env bash
# Start Pult locally after a pull: installs UI packages when they changed,
# builds the UI and the engine, and runs pultd.
#
#   ./dev.sh                      build the UI, run the engine; open http://localhost:7400
#   ./dev.sh --hot                also run Vite with hot reload; open http://localhost:5173
#   ./dev.sh -- --artnet-dest 192.168.178.127   anything after -- goes to pultd
set -euo pipefail
cd "$(dirname "$0")"

hot=0
pultd_args=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --hot) hot=1; shift ;;
    --) shift; pultd_args=("$@"); break ;;
    -h|--help) sed -n '2,8p' "$0"; exit 0 ;;
    *) echo "unknown option $1 (try --help)"; exit 1 ;;
  esac
done

need() { command -v "$1" >/dev/null || { echo "dev.sh: $1 is not installed ($2)"; exit 1; }; }
need cargo "https://rustup.rs"
need npm "https://nodejs.org, version 22 or newer"

# npm ci only when package-lock.json changed since the last install.
lock_hash=$(cksum ui/package-lock.json | cut -d' ' -f1)
if [[ ! -d ui/node_modules || "$(cat ui/node_modules/.lock-hash 2>/dev/null)" != "$lock_hash" ]]; then
  echo "==> installing UI packages"
  (cd ui && npm ci --no-audit --no-fund)
  echo "$lock_hash" > ui/node_modules/.lock-hash
fi

echo "==> building the UI"
(cd ui && npm run build --silent)

echo "==> building the engine"
cargo build --release -p pultd

if [[ $hot == 1 ]]; then
  (cd ui && exec npm run dev -- --clearScreen false) &
  vite=$!
  trap 'kill $vite 2>/dev/null || true' EXIT INT TERM
  echo "==> UI with hot reload on http://localhost:5173 (built UI also on :7400)"
else
  echo "==> open http://localhost:7400 (or https://<this ip>:7443 from other screens; controllers there need HTTPS)"
fi

# Ctrl-C stops the engine (and Vite with it).
./target/release/pultd --ui ui/dist ${pultd_args[@]+"${pultd_args[@]}"}
