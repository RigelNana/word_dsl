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

if [ -n "${CC:-}" ]; then
  CC_BIN="$CC"
elif command -v cc >/dev/null 2>&1; then
  CC_BIN="cc"
elif command -v gcc >/dev/null 2>&1; then
  CC_BIN="gcc"
elif command -v clang >/dev/null 2>&1; then
  CC_BIN="clang"
else
  echo "error: no C compiler found (tried cc, gcc, clang)" >&2
  exit 1
fi
OUT_FILE="$OUT_DIR/word_dsl.$EXT"

"$CC_BIN" -O2 "${SHARED_FLAGS[@]}" \
  -I "$SCRIPT_DIR/src" \
  "$SCRIPT_DIR/src/parser.c" \
  "$SCRIPT_DIR/src/scanner.c" \
  -o "$OUT_FILE"

echo "Installed Tree-sitter parser: $OUT_FILE"
