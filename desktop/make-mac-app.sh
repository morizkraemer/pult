#!/usr/bin/env bash
# Builds ~/Applications/Pult.app: Pult as its own app, with the touch driver
# (scripts/touch-mac.swift) inside. Needs Node and Xcode's command line tools.
# The UI comes live from pultd, so build again only when desktop/ or the
# touch driver changes.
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

npx @electron/packager . Pult --platform=darwin --arch="$arch" --out="$work/out" \
  --icon="$work/Pult.icns" --extra-resource="$work/touch-mac" \
  --app-bundle-id=local.pult.app --app-category-type=public.app-category.utilities \
  --ignore='^/out' --ignore='make-mac-app\.sh' --prune=true --overwrite --quiet
app="$work/out/Pult-darwin-$arch/Pult.app"
codesign --force --deep --sign "${PULT_SIGN_IDENTITY:--}" "$app"

mkdir -p "$HOME/Applications"
rm -rf "$HOME/Applications/Pult.app"
mv "$app" "$HOME/Applications/Pult.app"
echo "made $HOME/Applications/Pult.app"
