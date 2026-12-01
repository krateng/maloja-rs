#!/bin/sh
set -eu

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
GLEAM_DIR="$SCRIPT_DIR/gleam"
OUT_FILE="$SCRIPT_DIR/static/maloja.mjs"

(cd "$GLEAM_DIR" && gleam build)
esbuild "$GLEAM_DIR/frontend.mjs" --bundle --format=esm --outfile="$OUT_FILE"