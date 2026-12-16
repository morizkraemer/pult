#!/usr/bin/env bash
# Makes ~/Applications/Pult.app: opens Pult with scripts/kiosk.sh, on the
# touchscreen if it is connected. Clicked again, it brings that window to the
# front. Run this again after changing kiosk.sh or the engine's address.
#
#   scripts/make-mac-app.sh http://192.168.1.20:7400 [screen name, default T2234]
set -euo pipefail
cd "$(dirname "$0")/.."

url="${1:?usage: make-mac-app.sh <url> [screen name]}"
screen="${2:-T2234}"
app="$HOME/Applications/Pult.app"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
new="$work/Pult.app/Contents"
mkdir -p "$new/MacOS" "$new/Resources" "$work/Pult.iconset" "$HOME/Applications"

for s in 16 32 128 256 512; do
  sips -z $s $s ui/public/icon-512.png --out "$work/Pult.iconset/icon_${s}x$s.png" >/dev/null
done
iconutil -c icns "$work/Pult.iconset" -o "$new/Resources/Pult.icns"
cp scripts/kiosk.sh "$new/Resources/"

# Chrome started through `open` asks for its own permissions (local network).
cat > "$new/Resources/chrome" <<'S'
#!/bin/bash
exec open -na "Google Chrome" --args "$@"
S

{
  printf '#!/bin/bash\nurl=%q\nscreen=%q\n' "$url" "$screen"
  cat <<'S'
here="$(cd "$(dirname "$0")/../Resources" && pwd)"
profile="${PULT_KIOSK_PROFILE:-$HOME/.config/pult-kiosk}"

# Already open: bring it to the front.
lock="$(readlink "$profile/SingletonLock")"
pid="${lock##*-}"
if [[ -n "$pid" ]] && ps -p "$pid" -o command= | grep -q "Google Chrome"; then
  exec osascript -l JavaScript -e 'function run(a) { ObjC.import("AppKit");
    $.NSRunningApplication.runningApplicationWithProcessIdentifier(Number(a[0])).activateWithOptions(3) }' "$pid"
fi

# Top left corner of the touchscreen; empty if it is not connected.
PULT_KIOSK_POSITION="$(osascript -l JavaScript -e 'function run(a) { ObjC.import("AppKit");
  const all = $.NSScreen.screens, h = all.objectAtIndex(0).frame.size.height;
  for (let i = 0; i < all.count; i++) { const s = all.objectAtIndex(i), f = s.frame;
    if (s.localizedName.js.includes(a[0])) return f.origin.x + "," + (h - f.origin.y - f.size.height); }
  return "" }' "$screen")"
export PULT_KIOSK_POSITION PULT_CHROME="$here/chrome"
exec "$here/kiosk.sh" "$url"
S
} > "$new/MacOS/Pult"
chmod +x "$new/MacOS/Pult" "$new/Resources/chrome" "$new/Resources/kiosk.sh"

cat > "$new/Info.plist" <<'S'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Pult</string>
<key>CFBundleIdentifier</key><string>local.pult.kiosk</string>
<key>CFBundleExecutable</key><string>Pult</string>
<key>CFBundleIconFile</key><string>Pult</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>1.0</string>
<key>LSUIElement</key><true/>
</dict></plist>
S
codesign --force --sign - "$work/Pult.app" 2>/dev/null
rm -rf "$app"
mv "$work/Pult.app" "$app"
echo "made $app"
