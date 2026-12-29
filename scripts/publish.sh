#!/usr/bin/env bash
# Заливка на раздачу (dl.itndot.ru) после scripts/release.sh: appcast.xml, описание версии и лендинг (site/).
# DMG там больше не лежат (новые версии — в GitHub Releases); старые файлы на сервере остаются как есть.
# Использование: scripts/publish.sh   (адрес сервера — scripts/publish.conf, см. publish.conf.example)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CONF="$ROOT/scripts/publish.conf"
[ -f "$CONF" ] && source "$CONF"
HOST="${DL_HOST:?задай DL_HOST в scripts/publish.conf (см. publish.conf.example)}"
DEST="${DL_DEST:?задай DL_DEST в scripts/publish.conf}"
RS=(rsync -rltv --partial -e ssh)
echo "==> лендинг (site/)"
"${RS[@]}" "$ROOT/site/" "$HOST:$DEST"
echo "==> описания версий"
"${RS[@]}" --include='*.md' --exclude='*' "$ROOT/dist/" "$HOST:$DEST"
echo "==> appcast.xml (последним)"
"${RS[@]}" "$ROOT/dist/appcast.xml" "$HOST:$DEST"
ssh "$HOST" "chmod -R a+rX $DEST"
echo "готово: https://dl.itndot.ru/dictator/"
