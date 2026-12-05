#!/bin/bash
# Regenerates the README's images in docs/readme/: builds the demo (a made-up organization, see
# src/demo/), lets it walk through its scenes and save what the window shows, then frames the
# shots. macOS only, with Google Chrome installed for the framing.
#
# Keep the mouse away from the Crews window while it runs: a hovered message shows its actions.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

SHOTS="target/readme-shots"
cargo +nightly build --features demo
rm -rf "$SHOTS"
CREWS_SHOOT="$SHOTS" target/debug/Crews

count=$(find "$SHOTS" -name '*.png' | wc -l | tr -d ' ')
if [ "$count" -eq 0 ]; then
  echo "No screenshots were taken" >&2
  exit 1
fi
python3 -I scripts/frame-readme.py "$SHOTS" docs/readme
echo "Took $count screenshots, framed into docs/readme/"
