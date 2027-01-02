#!/bin/bash
# scripts/release-desktop.sh — выпуск бета-сборок для Windows и Linux (apps/desktop): артефакты CI → подпись → desktop.json.
# Как и у macOS, подпись ТОЛЬКО локально: ключ EdDSA (тот же, что у Sparkle) лежит в связке ключей Мака, в GitHub его нет.
#
#   scripts/release-desktop.sh --run <id>  [--version <v>] [--tag <тег>] [--out <каталог>] [--dry-run]
#                              [--create-release] [--publish-manifest]
#   scripts/release-desktop.sh --from-dir <каталог с артефактами> --version <v> ...   (без gh run download)
#
# По умолчанию (без флагов действий) скрипт ничего не публикует: скачивает артефакты, считает sha256/размер, подписывает
# vendor/sparkle/bin/sign_update и собирает в <out> (по умолчанию dist/desktop-<версия>): файлы для релиза, desktop.json, SHA256SUMS.txt.
#   --dry-run            не вызывает sign_update (подпись-заглушка, манифест нельзя публиковать) и запрещает оба флага публикации
#   --create-release     gh release create <тег> --prerelease с файлами и заметками (тег ставится на коммит прогона CI)
#   --publish-manifest   заливает desktop.json на раздачу (rsync, как scripts/publish.sh; адрес — scripts/publish.conf); ПОСЛЕДНИМ шагом,
#                        после проверки, что файлы релиза скачиваются
# Порядок выпуска: docs/RELEASE.md, раздел «Windows и Linux».
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
REPO="${GH_REPO:-itndot/dictator}"
die() { echo "release-desktop: $*" >&2; exit 1; }

RUN=""; VERSION_ARG=""; TAG=""; OUT=""; FROM=""; DRY=0; CREATE=0; PUBLISH=0
while [ $# -gt 0 ]; do
  case "$1" in
    --run) RUN="${2:?}"; shift 2 ;;
    --version) VERSION_ARG="${2:?}"; shift 2 ;;
    --tag) TAG="${2:?}"; shift 2 ;;
    --out) OUT="${2:?}"; shift 2 ;;
    --from-dir) FROM="${2:?}"; shift 2 ;;
    --dry-run) DRY=1; shift ;;
    --create-release) CREATE=1; shift ;;
    --publish-manifest) PUBLISH=1; shift ;;
    -h|--help) sed -n 2,20p "$0"; exit 0 ;;
    *) die "неизвестный аргумент $1" ;;
  esac
done
[ -n "$RUN" ] || [ -n "$FROM" ] || die "нужен --run <id прогона desktop.yml> или --from-dir <каталог>"
if [ "$DRY" = 1 ] && { [ "$CREATE" = 1 ] || [ "$PUBLISH" = 1 ]; }; then die "--dry-run несовместим с --create-release и --publish-manifest"; fi
command -v python3 >/dev/null || die "нужен python3"

WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
SRC="$WORK/in"; mkdir -p "$SRC"

# 1. артефакты
if [ -n "$FROM" ]; then
  [ -d "$FROM" ] || die "нет каталога $FROM"
  find "$FROM" -type f -exec cp {} "$SRC/" \;
else
  gh auth status >/dev/null 2>&1 || die "gh не авторизован"
  gh run view "$RUN" -R "$REPO" --json conclusion,headSha,workflowName --jq '.conclusion+" "+.headSha+" "+.workflowName' > "$WORK/run.txt" || die "нет прогона $RUN"
  read -r CONCL SHA WF < "$WORK/run.txt"
  [ "$CONCL" = "success" ] || die "прогон $RUN не зелёный ($CONCL)"
  echo "==> прогон $RUN: коммит ${SHA:0:10}"
  for a in dictator-windows-x64 dictator-linux-x86_64 dictator-linux-aarch64; do
    gh run download "$RUN" -R "$REPO" -n "$a" -D "$WORK/dl-$a"
    find "$WORK/dl-$a" -type f -exec cp {} "$SRC/" \;
  done
fi

# 2. версия по именам файлов: Dictator-<v>-windows-x64-setup.exe
SETUP="$(ls "$SRC"/Dictator-*-windows-x64-setup.exe 2>/dev/null | head -1 || true)"
[ -n "$SETUP" ] || die "в артефактах нет Dictator-<версия>-windows-x64-setup.exe"
V="$(basename "$SETUP" | sed -E 's/^Dictator-(.*)-windows-x64-setup\.exe$/\1/')"
[ -z "$VERSION_ARG" ] || [ "$VERSION_ARG" = "$V" ] || die "версия в артефактах $V, а запрошена $VERSION_ARG"
[[ "$V" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || die "странная версия $V"
TAG="${TAG:-desktop-v$V}"
OUT="${OUT:-$ROOT/dist/desktop-$V}"
echo "==> версия $V, тег $TAG, результат в $OUT"

# 3. имена файлов релиза (без «~» в адресах: версия deb 0.5.1~beta.1 в имени файла пишется через дефис)
rm -rf "$OUT"; mkdir -p "$OUT"
cp "$SETUP" "$OUT/Dictator-$V-windows-x64-setup.exe"
[ -f "$SRC/Dictator-$V-windows-x64.zip" ] && cp "$SRC/Dictator-$V-windows-x64.zip" "$OUT/"
for arch in x86_64 aarch64; do
  f="$SRC/Dictator-$V-$arch.AppImage"; [ -f "$f" ] || die "нет $f"; cp "$f" "$OUT/Dictator-$V-$arch.AppImage"
done
for pair in "amd64:x86_64" "arm64:aarch64"; do
  deb="${pair%%:*}"; arch="${pair##*:}"
  f="$(ls "$SRC"/dictator_*_"$deb".deb 2>/dev/null | head -1 || true)"; [ -n "$f" ] || die "нет .deb ($deb)"
  cp "$f" "$OUT/dictator_${V}_$deb.deb"
done

# 4. подпись (на Маке, ключ Sparkle из связки ключей)
SIGN="$ROOT/vendor/sparkle/bin/sign_update"
SIGS="$WORK/sigs.tsv"; : > "$SIGS"
for f in "$OUT"/*; do
  n="$(basename "$f")"; size=$(wc -c < "$f" | tr -d ' ')
  sha=$( (shasum -a 256 "$f" 2>/dev/null || sha256sum "$f") | cut -d' ' -f1)
  case "$n" in *.zip) continue ;; esac   # zip — только для ручной загрузки, в манифест не входит
  if [ "$DRY" = 1 ]; then sig="AAAA-dry-run-not-a-signature"; else
    [ -x "$SIGN" ] || die "нет $SIGN (scripts/fetch-sparkle.sh)"
    echo "==> подпись $n"
    o="$("$SIGN" "$f")" || die "sign_update не сработал для $n"
    sig="$(sed -nE 's/.*sparkle:edSignature="([^"]+)".*/\1/p' <<<"$o")"
    len="$(sed -nE 's/.*length="([0-9]+)".*/\1/p' <<<"$o")"
    [ -n "$sig" ] || die "не разобрал вывод sign_update для $n: $o"
    [ "$len" = "$size" ] || die "длина в подписи $len ≠ размер $size ($n)"
  fi
  printf '%s\t%s\t%s\t%s\n' "$n" "$size" "$sha" "$sig" >> "$SIGS"
done

# 5. desktop.json и SHA256SUMS.txt
NOTES_URL="https://github.com/$REPO/releases/tag/$TAG"
python3 -I - "$V" "$TAG" "$REPO" "$NOTES_URL" "$SIGS" "$OUT" "$DRY" <<'PY'
import json, sys, datetime
v, tag, repo, notes, sigs, out, dry = sys.argv[1:8]
keys = {  # имя файла → ключ в assets (их читает apps/desktop/src/install.rs)
    f"Dictator-{v}-windows-x64-setup.exe": "windows-x64-setup",
    f"Dictator-{v}-x86_64.AppImage": "linux-x86_64-appimage",
    f"Dictator-{v}-aarch64.AppImage": "linux-aarch64-appimage",
    f"dictator_{v}_amd64.deb": "linux-x86_64-deb",
    f"dictator_{v}_arm64.deb": "linux-aarch64-deb",
}
assets = {}
sums = []
for line in open(sigs, encoding="utf-8"):
    n, size, sha, sig = line.rstrip("\n").split("\t")
    sums.append(f"{sha}  {n}")
    if n in keys:
        assets[keys[n]] = {"url": f"https://github.com/{repo}/releases/download/{tag}/{n}", "size": int(size), "sha256": sha, "ed_signature": sig}
missing = sorted(set(keys.values()) - set(assets))
if missing: sys.exit("нет файлов для: " + ", ".join(missing))
m = {"schema": 1, "version": v, "notes_url": notes, "published": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "assets": assets}
json.dump(m, open(f"{out}/desktop.json", "w", encoding="utf-8"), indent=2, ensure_ascii=False); open(f"{out}/desktop.json", "a").write("\n")
open(f"{out}/SHA256SUMS.txt", "w").write("\n".join(sorted(sums, key=lambda s: s.split("  ")[1])) + "\n")
print("desktop.json:", len(assets), "файлов" + (" (ЗАГЛУШКИ ПОДПИСЕЙ, --dry-run)" if dry == "1" else ""))
PY

# 6. проверка: подписи сверяются тем же кодом, что в приложении (ключ SUPublicEDKey вшит в apps/desktop)
if [ "$DRY" = 0 ]; then
  BIN="${DICTATOR_BIN:-$ROOT/apps/desktop/target/release/dictator}"
  [ -x "$BIN" ] || die "для проверки нужен собранный $BIN (cd apps/desktop && cargo build --release) или DICTATOR_BIN=<путь>"
  "$BIN" --verify-manifest "$OUT/desktop.json" "$OUT" || die "проверка подписей не прошла — НЕ публиковать"
fi
echo "==> готово: $OUT"; ls -la "$OUT"
[ "$DRY" = 1 ] && { echo "(dry-run: ничего не опубликовано)"; exit 0; }

# 7. публикация — только по явным флагам
if [ "$CREATE" = 1 ]; then
  gh auth status >/dev/null 2>&1 || die "gh не авторизован"
  gh release view "$TAG" -R "$REPO" >/dev/null 2>&1 && die "релиз $TAG уже существует"
  NOTES="$ROOT/dist-extra/release-notes/desktop-$V.md"; [ -f "$NOTES" ] || die "нет $NOTES (заметки только по-английски)"
  TARGET="${SHA:-$(git rev-parse HEAD)}"
  FILES=("$OUT"/*); 
  gh release create "$TAG" "${FILES[@]}" -R "$REPO" --prerelease --target "$TARGET" --title "Dictator $V (Windows, Linux beta)" --notes-file "$NOTES"
  echo "==> релиз: $NOTES_URL"
  for f in "$OUT"/*.exe "$OUT"/*.deb; do
    code=$(curl -s -o /dev/null -L -w '%{http_code}' -I "https://github.com/$REPO/releases/download/$TAG/$(basename "$f")")
    [ "$code" = "200" ] || die "файл $(basename "$f") по ссылке релиза не отдаётся ($code) — манифест не публикую"
  done
fi
if [ "$PUBLISH" = 1 ]; then
  CONF="$ROOT/scripts/publish.conf"; [ -f "$CONF" ] && source "$CONF"
  HOST="${DL_HOST:?задай DL_HOST в scripts/publish.conf}"; DEST="${DL_DEST:?задай DL_DEST в scripts/publish.conf}"
  rsync -ltv --partial -e ssh "$OUT/desktop.json" "$HOST:$DEST"
  ssh "$HOST" "chmod a+r $DEST/desktop.json"
  echo "==> https://dl.itndot.ru/dictator/desktop.json"; curl -s https://dl.itndot.ru/dictator/desktop.json | head -5
fi
