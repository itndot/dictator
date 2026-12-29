#!/bin/bash
# scripts/make-dmg.sh [путь к .app] — dist/Dictator-<version>.dmg: Dictator.app + ярлык на /Applications (+ УСТАНОВКА.txt).
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
APP="${1:-$ROOT/build/Dictator.app}"
VERSION=$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$APP/Contents/Info.plist")
OUT="${DIST_DIR:-$ROOT/dist}"; mkdir -p "$OUT"
STAGE=$(mktemp -d)/Dictator; mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/Dictator.app"; ln -s /Applications "$STAGE/Applications"
[ -f "$ROOT/dist-extra/УСТАНОВКА.txt" ] && cp "$ROOT/dist-extra/УСТАНОВКА.txt" "$STAGE/УСТАНОВКА.txt"
rm -f "$OUT/Dictator-$VERSION.dmg"
hdiutil create -volname "Dictator $VERSION" -srcfolder "$STAGE" -ov -format UDZO -fs HFS+ "$OUT/Dictator-$VERSION.dmg" >/dev/null
# подпись DMG тем же Developer ID (если есть); нотаризация DMG — только при NOTARY_PROFILE и NOTARIZE=1
CONF_ID="$(grep -E '^SIGN_IDENTITY=' apps/macos/signing.conf 2>/dev/null | cut -d= -f2)"; IDENT="${SIGN_IDENTITY:-$CONF_ID}"
if [ -n "$IDENT" ] && security find-identity -v -p codesigning | grep "$IDENT" | grep -q "Developer ID Application"; then
  codesign --force -s "$IDENT" --timestamp "$OUT/Dictator-$VERSION.dmg" && echo "DMG подписан Developer ID"
  if [ "$NOTARIZE" = "1" ]; then
    : "${NOTARY_PROFILE:?задай NOTARY_PROFILE}"
    xcrun notarytool submit "$OUT/Dictator-$VERSION.dmg" --keychain-profile "$NOTARY_PROFILE" --wait
    xcrun stapler staple "$OUT/Dictator-$VERSION.dmg"
  fi
fi
echo "$OUT/Dictator-$VERSION.dmg ($(du -h "$OUT/Dictator-$VERSION.dmg" | cut -f1))"
