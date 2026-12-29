#!/usr/bin/env bash
# Заливка обновлений Dictator на раздачу (dl.itndot.ru).
# Использование: scripts/publish.sh [папка-источник]   (по умолчанию ../dist)
# Сначала бинарники, appcast.xml — последним.
set -euo pipefail
SRC="${1:-$(cd "$(dirname "$0")/.." && pwd)/dist}"
CONF="$(cd "$(dirname "$0")" && pwd)/publish.conf"
[ -f "$CONF" ] && source "$CONF"
HOST="${DL_HOST:?задай DL_HOST в scripts/publish.conf (см. publish.conf.example)}"
DEST="${DL_DEST:?задай DL_DEST в scripts/publish.conf}"
[ -d "$SRC" ] || { echo "нет папки $SRC" >&2; exit 1; }
SRC="${SRC%/}/"
RS=(rsync -rltv --partial -e ssh)
echo "==> бинарники"
"${RS[@]}" --exclude='appcast.xml' "$SRC" "$HOST:$DEST"
if [ -f "${SRC}appcast.xml" ]; then
  echo "==> appcast.xml (последним)"
  "${RS[@]}" "${SRC}appcast.xml" "$HOST:$DEST"
else
  echo "appcast.xml не найден — залиты только файлы" >&2
fi
ssh "$HOST" "chmod -R a+rX $DEST"
echo "готово: см. FEED_URL в apps/macos/update.conf"
