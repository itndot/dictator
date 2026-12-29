#!/bin/bash
# Скачивает Sparkle (бинарный релиз) в vendor/sparkle: Sparkle.framework + bin/ (generate_keys, generate_appcast, sign_update). Проверяет sha256.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VER=2.11.1
SHA256=d1ab0b72bb04127d1bc3c530a65521a69399149c772d18937e4b5a18a73ade98
DEST="$ROOT/vendor/sparkle"
[ -d "$DEST/Sparkle.framework" ] && { echo "Sparkle уже в $DEST"; exit 0; }
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
curl -fsSL --retry 3 -o "$TMP/sparkle.tar.xz" "https://github.com/sparkle-project/Sparkle/releases/download/$VER/Sparkle-$VER.tar.xz"
echo "$SHA256  $TMP/sparkle.tar.xz" | shasum -a 256 -c -
mkdir -p "$TMP/x" "$DEST"; tar -xf "$TMP/sparkle.tar.xz" -C "$TMP/x"
cp -R "$TMP/x/Sparkle.framework" "$TMP/x/bin" "$TMP/x/LICENSE" "$DEST/"
echo "Sparkle $VER → $DEST"
