#!/bin/bash
# scripts/make-dmg.sh [путь к .app] — dist/Dictator-<version>.dmg: окно «перетащи в Applications».
# Внутри только Dictator.app и ярлык Applications (+ скрытые фон и значок тома). Раскладка окна пишется в .DS_Store через Finder.
# Только hdiutil + AppleScript + штатные утилиты macOS. Подпись Developer ID и нотаризация — как раньше (NOTARIZE=1 NOTARY_PROFILE=…).
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
APP="${1:-$ROOT/build/Dictator.app}"
VERSION=$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$APP/Contents/Info.plist")
OUT="${DIST_DIR:-$ROOT/dist}"; mkdir -p "$OUT"
VOL="Dictator"; MNT="/Volumes/$VOL"
[ -e "$MNT" ] && { echo "Том $MNT уже смонтирован — извлеки его и повтори" >&2; exit 1; }
TMP=$(mktemp -d); RW="$TMP/rw.dmg"
trap 'hdiutil detach "$MNT" -force >/dev/null 2>&1 || true; rm -rf "$TMP"' EXIT

# фон окна (вектор → PNG @1x/@2x → один многоразрешающий TIFF)
swift scripts/dmg-bg.swift "$TMP" >/dev/null
tiffutil -cathidpicheck "$TMP/background.png" "$TMP/background@2x.png" -out "$TMP/background.tiff" 2>/dev/null

hdiutil create -size 160m -fs HFS+ -volname "$VOL" -ov "$RW" >/dev/null
hdiutil attach "$RW" -nobrowse -noverify -noautoopen -mountpoint "$MNT" >/dev/null
ditto "$APP" "$MNT/Dictator.app"
ln -s /Applications "$MNT/Applications"
mkdir "$MNT/.background"; cp "$TMP/background.tiff" "$MNT/.background/background.tiff"
chflags hidden "$MNT/.background"

# раскладка: окно 640×400 (+22 заголовок), значки 128 pt, фон
osascript <<AS
tell application "Finder"
  tell disk "$VOL"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {200, 120, 840, 542}
    set vo to the icon view options of container window
    set arrangement of vo to not arranged
    set icon size of vo to 128
    set text size of vo to 13
    set background picture of vo to file ".background:background.tiff"
    set position of item "Dictator.app" of container window to {170, 190}
    set position of item "Applications" of container window to {470, 190}
    update without registering applications
    delay 2
    close
  end tell
end tell
AS
for i in 1 2 3 4 5 6 7 8 9 10; do [ -f "$MNT/.DS_Store" ] && break; sleep 1; done
[ -f "$MNT/.DS_Store" ] || { echo "Finder не записал .DS_Store" >&2; exit 1; }
chflags hidden "$MNT/.DS_Store" 2>/dev/null || true
# значок тома — после Finder (иначе он удаляет .VolumeIcon.icns при закрытии окна)
cp "$ROOT/apps/macos/Resources/AppIcon.icns" "$MNT/.VolumeIcon.icns"; chflags hidden "$MNT/.VolumeIcon.icns"
SetFile -a C "$MNT"
sync; sleep 1
for i in 1 2 3 4 5; do hdiutil detach "$MNT" >/dev/null 2>&1 && break; sleep 2; done
[ -e "$MNT" ] && { hdiutil detach "$MNT" -force >/dev/null; }

DMG="$OUT/Dictator-$VERSION.dmg"; rm -f "$DMG"
hdiutil convert "$RW" -format UDZO -imagekey zlib-level=9 -o "$DMG" >/dev/null
# подпись DMG тем же Developer ID (если есть); нотаризация DMG — только при NOTARY_PROFILE и NOTARIZE=1
CONF_ID="$(grep -E '^SIGN_IDENTITY=' apps/macos/signing.conf 2>/dev/null | cut -d= -f2)"; IDENT="${SIGN_IDENTITY:-$CONF_ID}"
if [ -n "$IDENT" ] && security find-identity -v -p codesigning | grep "$IDENT" | grep -q "Developer ID Application"; then
  codesign --force -s "$IDENT" --timestamp "$DMG" && echo "DMG подписан Developer ID"
  if [ "$NOTARIZE" = "1" ]; then
    : "${NOTARY_PROFILE:?задай NOTARY_PROFILE}"
    xcrun notarytool submit "$DMG" --keychain-profile "$NOTARY_PROFILE" --wait
    xcrun stapler staple "$DMG"
  fi
fi
echo "$DMG ($(du -h "$DMG" | cut -f1))"
