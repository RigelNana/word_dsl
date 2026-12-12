#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT_DIR="${1:-${XDG_DATA_HOME:-$HOME/.local/share}/nvim/site/parser}"
mkdir -p "$OUT_DIR"

EXT="so"
SHARED_FLAGS=(-shared -fPIC)
case "$(uname -s)" in
  Darwin)
    EXT="so"
    SHARED_FLAGS=(-dynamiclib -fPIC)
    ;;
  MINGW*|MSYS*|CYGWIN*)
    EXT="dll"
    SHARED_FLAGS=(-shared)
    ;;
esac

CC_BIN="${CC:-cc}"
OUT_FILE="$OUT_DIR/word_dsl.$EXT"

"$CC_BIN" -O2 "${SHARED_FLAGS[@]}" \
  -I "$SCRIPT_DIR/src" \
  "$SCRIPT_DIR/src/parser.c" \
  "$SCRIPT_DIR/src/scanner.c" \
  -o "$OUT_FILE"

echo "Installed Tree-sitter parser: $OUT_FILE"
