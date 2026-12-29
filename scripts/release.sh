#!/bin/bash
# scripts/release.sh — выпуск версии из файла VERSION: сборка (universal), подпись, нотаризация, DMG, GitHub Release, appcast, лендинг, Homebrew tap.
# Подпись и нотаризация — ТОЛЬКО локально (сертификат и профиль notarytool в связке ключей; ключ Sparkle там же). В GitHub секретов нет.
# Запуск: NOTARY_PROFILE=<профиль> NOTARIZE=1 scripts/release.sh
# Условия: чистое дерево на main, всё запушено, gh авторизован, такого релиза ещё нет.
# На раздачу (сервер) НИЧЕГО не заливается — это делает scripts/publish.sh (appcast.xml, описание, лендинг).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
source apps/macos/update.conf
REPO="${GH_REPO:-itndot/dictator}"; TAP_REPO="${TAP_REPO:-itndot/homebrew-tap}"
GIT_ID=(-c user.name=itndot -c user.email=199218226+itndot@users.noreply.github.com)
V=$(tr -d '[:space:]' < VERSION)
die() { echo "release: $*" >&2; exit 1; }

# 1. проверки перед стартом
[ -z "$(git status --porcelain)" ] || die "дерево не чистое — закоммить изменения"
[ "$(git rev-parse --abbrev-ref HEAD)" = "main" ] || die "релиз только из main"
git fetch -q origin main
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || die "HEAD не совпадает с origin/main — запушь (или подтяни) коммиты"
gh auth status >/dev/null 2>&1 || die "gh не авторизован"
gh release view "v$V" -R "$REPO" >/dev/null 2>&1 && die "релиз v$V уже существует"
[ -f "dist-extra/release-notes/$V.md" ] || die "нет dist-extra/release-notes/$V.md"
./scripts/check-public.sh
COMMIT="${RELEASE_COMMIT:-$(git rev-parse HEAD)}"   # коммит, из которого собрана сборка (при REUSE_BUILD=1 его можно задать явно)

# 2. сборка, DMG (с нотаризацией при NOTARIZE=1)
DMG="dist/Dictator-$V.dmg"
# REUSE_BUILD=1 — продолжить прерванный выпуск с уже нотаризованным dist/Dictator-<версия>.dmg, не собирая заново
if [ "${REUSE_BUILD:-0}" = "1" ] && [ -f "$DMG" ]; then echo "release: беру готовый $DMG"; else
  UNIVERSAL=1 ./apps/macos/build.sh ${NOTARIZE:+--notarize}
  ./scripts/make-dmg.sh build/Dictator.app
fi

# 3. описание версии (ru + en) и appcast без дельт; ссылки новых версий — на GitHub Releases, старые остаются на раздаче
rm -f dist/Dictator.dmg dist/*.delta   # дубликаты и дельты не нужны: generate_appcast считает Dictator.dmg второй копией версии
python3 -I scripts/release-notes.py combined "$V" > "dist/Dictator-$V.md"
vendor/sparkle/bin/generate_appcast dist --embed-release-notes --maximum-deltas 0 --download-url-prefix "${FEED_URL%/*}/" -o dist/appcast.xml 2>&1 | tail -5
python3 -I - "$FEED_URL" "$REPO" <<'PY'
import re, sys
feed, repo = sys.argv[1:3]; base = feed.rsplit("/", 1)[0] + "/"
p = "dist/appcast.xml"; t = open(p, encoding="utf-8").read()
def vt(s): return tuple(int(x) for x in s.split("."))
def fix(m):
    name, ver = m.group(1), m.group(2)
    if vt(ver) >= (0, 4, 2): return f'url="https://github.com/{repo}/releases/download/v{ver}/{name}"'
    return m.group(0)
t = re.sub(r'url="[^"]*/(Dictator-(\d+\.\d+\.\d+)\.dmg)"', fix, t)
open(p, "w", encoding="utf-8").write(t)
PY
# подпись enclosure считается от файла, а не от адреса — менять URL безопасно
cp "$DMG" dist/Dictator.dmg
SHA=$(shasum -a 256 "$DMG" | cut -d' ' -f1)

# 4. GitHub Release: тег ставится на коммит, из которого собрано
gh release create "v$V" "$DMG" dist/Dictator.dmg -R "$REPO" --target "$COMMIT" --title "Dictator $V" --notes-file "dist/Dictator-$V.md"
echo "release: https://github.com/$REPO/releases/tag/v$V"

# 5. лендинг: версия, дата, «Что нового» (один шаблон, без JS)
python3 -I scripts/release-notes.py site "$V" site/index.html ru
python3 -I scripts/release-notes.py site "$V" site/en/index.html en
git add site; git "${GIT_ID[@]}" commit -q -m "chore(site): show version $V on the landing"
git push -q origin main

# 6. Homebrew tap
./scripts/update-tap.sh "$V" "$SHA" "$TAP_REPO"

echo
echo "Готово. Дальше: scripts/publish.sh (appcast.xml, описание, лендинг → раздача)."
echo "sha256 DMG: $SHA"
