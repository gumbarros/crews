#!/bin/bash
# Builds the release binary and wraps it in target/release/Crews.app (ad-hoc signed, local use only).
# Pass --install to also copy the bundle to ~/Applications.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/release/Crews.app"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"

cargo +nightly build --release --manifest-path "$ROOT/Cargo.toml" --bin Crews --bin crews-login

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$ROOT/target/release/Crews" "$APP/Contents/MacOS/Crews"
# The login page opens its sign-in window by running this helper from next to the app binary
cp "$ROOT/target/release/crews-login" "$APP/Contents/MacOS/"
cp "$ROOT/resources/macos/AppIcon.icns" "$APP/Contents/Resources/"
cp -R "$ROOT/resources" "$ROOT/images" "$APP/Contents/Resources/"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Crews</string>
  <key>CFBundleDisplayName</key><string>Crews</string>
  <key>CFBundleIdentifier</key><string>local.crews.app</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleExecutable</key><string>Crews</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST

codesign --force --sign - "$APP"
echo "Built $APP"

if [[ "${1:-}" == "--install" ]]; then
  mkdir -p "$HOME/Applications"
  rm -rf "$HOME/Applications/Crews.app"
  cp -R "$APP" "$HOME/Applications/"
  echo "Installed $HOME/Applications/Crews.app"
fi
