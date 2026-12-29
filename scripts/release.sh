#!/bin/bash
# scripts/release.sh — сборка (universal), подпись, DMG, appcast. НИЧЕГО не загружает на сервер.
# Версия — из файла VERSION. Подпись обновлений EdDSA — приватный ключ из связки ключей (generate_keys); в проект не попадает.
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
source apps/macos/update.conf
# NOTARIZE=1 + NOTARY_PROFILE=<профиль>: app нотаризуется и стейплится ДО упаковки в DMG, затем нотаризуется сам DMG.
UNIVERSAL=1 ./apps/macos/build.sh ${NOTARIZE:+--notarize}
./scripts/make-dmg.sh build/Dictator.app
PREFIX="${FEED_URL%/*}/"
rm -f dist/Dictator.dmg
V0=$(tr -d "[:space:]" < VERSION); [ -f "dist-extra/release-notes/$V0.md" ] && cp "dist-extra/release-notes/$V0.md" "dist/Dictator-$V0.md"   # описание версии для окна обновления
vendor/sparkle/bin/generate_appcast dist --embed-release-notes --download-url-prefix "$PREFIX" -o dist/appcast.xml 2>&1 | tail -5
echo
cp dist-extra/УСТАНОВКА.txt dist/УСТАНОВКА.txt
V=$(tr -d "[:space:]" < VERSION); cp "dist/Dictator-$V.dmg" dist/Dictator.dmg
echo "Готово: $(ls dist)"
echo "Залей содержимое dist/ (DMG + appcast.xml) по адресу FEED_URL: $FEED_URL"
