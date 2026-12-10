#!/bin/bash
# Wraps the release binaries from target/release in dist/Crews-<version>-linux-x86_64.AppImage.
# Run `cargo +nightly build --release --bin Crews --bin crews-login` first.
# The AppImage uses the system's GTK 3 and WebKitGTK 4.1 (needed by the sign-in window).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
ARCH="${ARCH:-x86_64}"
APPDIR="$ROOT/dist/AppDir"
OUT="$ROOT/dist/Crews-$VERSION-linux-$ARCH.AppImage"

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/crews" "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/scalable/apps"

install -m755 "$ROOT/target/release/Crews" "$ROOT/target/release/crews-login" "$APPDIR/usr/bin/"
cp -R "$ROOT/resources" "$ROOT/images" "$APPDIR/usr/share/crews/"
rm -rf "$APPDIR/usr/share/crews/resources/macos"
install -m755 "$ROOT/packaging/linux/AppRun" "$APPDIR/AppRun"
cp "$ROOT/resources/crews.desktop" "$APPDIR/crews.desktop"
cp "$ROOT/resources/crews.desktop" "$APPDIR/usr/share/applications/"
cp "$ROOT/resources/crews.svg" "$APPDIR/crews.svg"
cp "$ROOT/resources/crews.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/"
# .DirIcon must be a PNG (thumbnailers use it)
if command -v rsvg-convert >/dev/null; then
  rsvg-convert -w 256 -h 256 "$ROOT/resources/crews.svg" -o "$APPDIR/.DirIcon"
fi

APPIMAGETOOL="${APPIMAGETOOL:-$ROOT/dist/appimagetool}"
if [[ ! -x "$APPIMAGETOOL" ]]; then
  curl -fsSL -o "$APPIMAGETOOL" \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$ARCH.AppImage"
  chmod +x "$APPIMAGETOOL"
fi

# Extract-and-run so it works without FUSE (CI runners, containers)
APPIMAGE_EXTRACT_AND_RUN=1 ARCH="$ARCH" "$APPIMAGETOOL" --no-appstream "$APPDIR" "$OUT"
echo "Built $OUT"
