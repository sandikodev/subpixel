#!/usr/bin/env bash
set -euo pipefail

PREFIX="${PREFIX:-$HOME/.local/bin}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

echo "==> Building subpixel-mcp (release) from $REPO_ROOT ..."
cd "$REPO_ROOT"
cargo build --release -p subpixel-mcp

TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}"
BIN_SRC="$TARGET_DIR/release/subpixel-mcp"
if [ ! -x "$BIN_SRC" ]; then
  echo "Error: expected binary not found at $BIN_SRC" >&2
  exit 1
fi

mkdir -p "$PREFIX"
install -m 755 "$BIN_SRC" "$PREFIX/subpixel-mcp"
echo "==> Installed: $PREFIX/subpixel-mcp ($("$PREFIX/subpixel-mcp" --version))"

if [[ ":$PATH:" != *":$PREFIX:"* ]]; then
  echo "Note: add $PREFIX to your PATH (e.g., export PATH=\"$PREFIX:\$PATH\")."
fi

echo ""
echo "==> Running subpixel-mcp doctor..."
"$PREFIX/subpixel-mcp" doctor || true

echo ""
echo "==> Copy one of the following snippets for your agent harness:"
"$PREFIX/subpixel-mcp" setup --bin "$PREFIX/subpixel-mcp" --client all
