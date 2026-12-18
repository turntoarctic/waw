#!/usr/bin/env bash
# Build and package the macOS artifact. This is an unsigned experimental build.
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
VARIANT="${1:-macos-arm64}"
TARGET="${2:-}"

BUILD_ARGS=(build --release --locked)
if [[ -n "$TARGET" ]]; then
  BUILD_ARGS+=(--target "$TARGET")
  BIN_DIR="$ROOT/target/$TARGET/release"
else
  BIN_DIR="$ROOT/target/release"
fi

cargo "${BUILD_ARGS[@]}"

BIN="$BIN_DIR/gpui-hello"
if [[ ! -f "$BIN" ]]; then
  echo "Built executable not found: $BIN" >&2
  exit 1
fi

STAGE="$ROOT/target/package/$VARIANT"
rm -rf "$STAGE"
mkdir -p "$STAGE"
cp "$BIN" "$STAGE/gpui-hello"
chmod +x "$STAGE/gpui-hello"
cp "$ROOT/README.md" "$STAGE/README.md"

DIST="$ROOT/dist"
mkdir -p "$DIST"
ARCHIVE="$DIST/gpui-hello-$VARIANT.tar.gz"
rm -f "$ARCHIVE"
tar -czf "$ARCHIVE" -C "$STAGE" .

(
  cd "$DIST"
  shasum -a 256 "gpui-hello-$VARIANT.tar.gz" > "gpui-hello-$VARIANT.sha256"
)

echo "Packaged: $ARCHIVE"
ls -lh "$ARCHIVE"
