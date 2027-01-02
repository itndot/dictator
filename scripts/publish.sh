#!/usr/bin/env bash
# Заливка на раздачу (dl.itndot.ru) после scripts/release.sh: appcast.xml, описание версии и русский лендинг (сборка scripts/build-site.py → build/site/dl).
# Английский сайт (dictator.itndot.com) выкладывает GitHub Pages сам (.github/workflows/pages.yml).
# DMG там больше не лежат (новые версии — в GitHub Releases); старые файлы на сервере остаются как есть.
# Использование: scripts/publish.sh   (адрес сервера — scripts/publish.conf, см. publish.conf.example)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CONF="$ROOT/scripts/publish.conf"
[ -f "$CONF" ] && source "$CONF"
HOST="${DL_HOST:?задай DL_HOST в scripts/publish.conf (см. publish.conf.example)}"
DEST="${DL_DEST:?задай DL_DEST в scripts/publish.conf}"
RS=(rsync -rltv --partial -e ssh)
echo "==> лендинг (сборка для dl.itndot.ru)"
python3 -I "$ROOT/scripts/build-site.py" >/dev/null
"${RS[@]}" "$ROOT/build/site/dl/" "$HOST:$DEST"
echo "==> описания версий"
"${RS[@]}" --include='*.md' --exclude='*' "$ROOT/dist/" "$HOST:$DEST"
echo "==> appcast.xml (последним)"
"${RS[@]}" "$ROOT/dist/appcast.xml" "$HOST:$DEST"
ssh "$HOST" "chmod -R a+rX $DEST"
echo "готово: https://dl.itndot.ru/dictator/"
