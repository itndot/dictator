#!/bin/bash
# scripts/make-tray-icon.sh <N> — ставит концепт N из assets/tray-candidates как иконку менюбара (apps/macos/Resources/TrayIdle*.png, template).
# Пересобрать картинки/монтаж: swift scripts/tray-render.swift assets/tray-candidates. Потом apps/macos/build.sh --install.
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; N="${1:?номер концепта 1-6}"
D="$ROOT/assets/tray-candidates"
swift "$ROOT/scripts/tray-render.swift" "$D" >/dev/null
SRC=$(ls "$D"/$N-*-idle.png | head -1); [ -f "$SRC" ] || { echo "нет концепта $N"; exit 1; }
mkdir -p "$ROOT/apps/macos/Resources"
cp "$SRC" "$ROOT/apps/macos/Resources/TrayIdle.png"
cp "${SRC%.png}@2x.png" "$ROOT/apps/macos/Resources/TrayIdle@2x.png"
echo "tray icon -> концепт $N ($(basename "$SRC"))"
