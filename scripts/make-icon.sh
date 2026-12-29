#!/bin/bash
# scripts/make-icon.sh <исходник.png> — собирает assets/AppIcon.png (1024, плитка 824 по сетке Apple, прозрачные поля)
# и apps/macos/Resources/AppIcon.icns. Для смены иконки: запустить с другим исходником и пересобрать приложение.
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC="${1:-$ROOT/assets/icon-candidates/d-mono1.png}"
mkdir -p "$ROOT/assets" "$ROOT/apps/macos/Resources"
swift "$ROOT/scripts/icon-render.swift" "$SRC" "$ROOT/assets/AppIcon.png"
SET=$(mktemp -d)/AppIcon.iconset; mkdir -p "$SET"
for s in 16 32 128 256 512; do
  sips -z $s $s "$ROOT/assets/AppIcon.png" --out "$SET/icon_${s}x${s}.png" >/dev/null
  sips -z $((s*2)) $((s*2)) "$ROOT/assets/AppIcon.png" --out "$SET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$SET" -o "$ROOT/apps/macos/Resources/AppIcon.icns"
echo "icns -> apps/macos/Resources/AppIcon.icns"
