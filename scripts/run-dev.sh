#!/bin/bash
# Builds the debug app and runs it as "Crews <branch>", so Cmd-Tab and the Dock tell the dev
# builds of each worktree apart (an unbundled program shows as the name of its binary).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

cargo +nightly build

BRANCH="$(git rev-parse --abbrev-ref HEAD)"
BIN="target/debug/Crews ${BRANCH//\//-}"
# An APFS clone, so it costs nothing; crews-login stays next to it in target/debug
rm -f "$BIN"
cp -c target/debug/Crews "$BIN"
exec "./$BIN" "$@"
