#!/usr/bin/env bash
# Builds ~/Applications/Pult.app: Pult as its own app, with the touch driver
# (scripts/touch-mac.swift) and Pult Engine (desktop/engine: pultd and the
# built UI, for "This Mac") inside. Needs Node, Rust and Xcode's command line
# tools. The UI comes live from the engine, so for an engine elsewhere build
# again only when desktop/ or the touch driver changes; the engine on this
# Mac serves the UI built into the app, so it gets a new UI with a new build.
#
#   desktop/make-mac-app.sh
#
# macOS ties the Accessibility / Input Monitoring permission to the app's
# signature. Signed ad hoc (the default) it can ask again after every build;
# PULT_SIGN_IDENTITY="<a certificate in your keychain>" keeps it.
set -euo pipefail
cd "$(dirname "$0")"

arch="$(uname -m)"; [[ "$arch" == x86_64 ]] && arch=x64
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

npm ci --no-audit --no-fund
mkdir -p "$work/Pult.iconset"
for s in 16 32 128 256 512; do
  sips -z $s $s ../ui/public/icon-512.png --out "$work/Pult.iconset/icon_${s}x$s.png" >/dev/null
done
iconutil -c icns "$work/Pult.iconset" -o "$work/Pult.icns"
swiftc -O ../scripts/touch-mac.swift -o "$work/touch-mac"

# Pult Engine.app: its own small app, so the engine outlives Pult.
eng="$work/Pult Engine.app/Contents"
mkdir -p "$eng/MacOS" "$eng/Resources"
swiftc -O engine/PultEngine.swift -o "$eng/MacOS/Pult Engine"
(cd .. && cargo build --release -p pultd)
cp ../target/release/pultd "$eng/Resources/pultd"
(cd ../ui && npm ci --no-audit --no-fund && npm run build)
cp -R ../ui/dist "$eng/Resources/ui"
mkdir -p "$work/Engine.iconset"
for s in 16 32 128 256 512; do
  sips -z $s $s engine/icon.png --out "$work/Engine.iconset/icon_${s}x$s.png" >/dev/null
done
iconutil -c icns "$work/Engine.iconset" -o "$eng/Resources/Pult.icns"
version="$(node -p 'require("./package.json").version')"
cat > "$eng/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Pult Engine</string>
  <key>CFBundleDisplayName</key><string>Pult Engine</string>
  <key>CFBundleIdentifier</key><string>local.pult.engine</string>
  <key>CFBundleExecutable</key><string>Pult Engine</string>
  <key>CFBundleIconFile</key><string>Pult.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSLocalNetworkUsageDescription</key><string>Pult Engine sends DMX (Art-Net, sACN) and lets other screens connect.</string>
</dict></plist>
PLIST

npx @electron/packager . Pult --platform=darwin --arch="$arch" --out="$work/out" \
  --icon="$work/Pult.icns" --extra-resource="$work/touch-mac" --extra-resource="$work/Pult Engine.app" \
  --app-bundle-id=local.pult.app --app-category-type=public.app-category.utilities \
  --ignore='^/out' --ignore='^/engine/' --ignore='make-mac-app\.sh' --prune=true --overwrite --quiet
app="$work/out/Pult-darwin-$arch/Pult.app"
codesign --force --deep --sign "${PULT_SIGN_IDENTITY:--}" "$app"

mkdir -p "$HOME/Applications"
rm -rf "$HOME/Applications/Pult.app"
mv "$app" "$HOME/Applications/Pult.app"
echo "made $HOME/Applications/Pult.app"
