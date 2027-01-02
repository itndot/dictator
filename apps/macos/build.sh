#!/bin/bash
# Сборка Dictator.app.
#   apps/macos/build.sh [--install] [--notarize]
# Переменные: SIGN_IDENTITY (по умолчанию ad-hoc «-»; Developer ID — через apps/macos/signing.conf, см. signing.conf.example), APP_OUT (куда собрать, по умолчанию build/Dictator.app),
#   UNIVERSAL=1 (arm64+x86_64), ATS_LOCAL=1 (ТОЛЬКО тестовая сборка: разрешает http://localhost для проверки обновлений),
#   AUTO_INSTALL=1 (тестовая копия: тихая установка обновления), BUNDLE_ID_OVERRIDE (тестовая копия),
#   FEED_URL (перекрывает apps/macos/update.conf), MODELS_SRC (откуда брать модели для бандла).
set -e
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"; cd "$ROOT"
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
INSTALL=0; NOTARIZE=0
for a in "$@"; do case "$a" in --install) INSTALL=1;; --notarize) NOTARIZE=1;; esac; done
APP="${APP_OUT:-$ROOT/build/Dictator.app}"
# identity: окружение → apps/macos/signing.conf (Developer ID) → ad-hoc
CONF_ID=""; [ -f apps/macos/signing.conf ] && CONF_ID="$(grep -E '^SIGN_IDENTITY=' apps/macos/signing.conf | cut -d= -f2)"
IDENT="${SIGN_IDENTITY:-${DICTATOR_SIGN_IDENTITY:-}}"
if [ -z "$IDENT" ] && [ -n "$CONF_ID" ] && security find-identity -v -p codesigning | grep -q "$CONF_ID"; then IDENT="$CONF_ID"; fi
[ -z "$IDENT" ] && IDENT="-"
DEVID=0; security find-identity -v -p codesigning | grep "$IDENT" | grep -q "Developer ID Application" && DEVID=1
SIGN_OPTS=(); ENT=()
if [ $DEVID -eq 1 ]; then SIGN_OPTS=(--options runtime --timestamp); ENT=(--entitlements apps/macos/Dictator.entitlements); echo "подпись: Developer ID (hardened runtime)"; else echo "подпись: ad-hoc ($IDENT)"; fi
BUNDLE_ID="${BUNDLE_ID_OVERRIDE:-ru.itndot.dictator}"
VERSION="${VERSION_OVERRIDE:-$(tr -d "[:space:]" < VERSION)}"
IFS=. read -r MA MI PA <<< "$VERSION"; BUILD=$((MA*10000 + MI*100 + PA))      # монотонный: 0.3.0 → 300, 0.3.1 → 301
source apps/macos/update.conf; FEED_URL="${FEED_URL_OVERRIDE:-$FEED_URL}"
PUBKEY="$(tr -d '[:space:]' < apps/macos/update-public-key.txt)"
MODELS_SRC="${MODELS_SRC:-$HOME/Library/Application Support/Dictator/models}"
FW=vendor/sparkle/Sparkle.framework

python3 -I scripts/gen-tokens.py >/dev/null
python3 -I scripts/gen-sounds.py >/dev/null
ARCHS="arm64"; [ "$UNIVERSAL" = "1" ] && ARCHS="arm64 x86_64"
LIBS=()
for A in $ARCHS; do
  if [ "$A" = "arm64" ]; then T=aarch64-apple-darwin; else T=x86_64-apple-darwin; rustup target add $T >/dev/null 2>&1 || true; fi
  (cd core && cargo build --release --target $T 2>&1 | grep -E "^error" -A8 || true)
done
rm -rf "$APP"; mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APP/Contents/Frameworks"
BINS=()
for A in $ARCHS; do
  if [ "$A" = "arm64" ]; then T=aarch64-apple-darwin; else T=x86_64-apple-darwin; fi
  OUTB="build/Dictator-$A"
  swiftc -O -swift-version 5 -target $A-apple-macos15.0 -I core/include -F vendor/sparkle \
    apps/macos/Sources/*.swift apps/macos/Sources/Generated/*.swift core/target/$T/release/libdictator_core.a \
    -framework AppKit -framework AVFoundation -framework CoreMedia -framework UniformTypeIdentifiers -framework ServiceManagement -framework ApplicationServices -framework Sparkle \
    -Xlinker -rpath -Xlinker @executable_path/../Frameworks -o "$OUTB"
  BINS+=("$OUTB")
done
if [ ${#BINS[@]} -gt 1 ]; then lipo -create "${BINS[@]}" -o "$APP/Contents/MacOS/Dictator"; else cp "${BINS[0]}" "$APP/Contents/MacOS/Dictator"; fi
rm -f build/Dictator-arm64 build/Dictator-x86_64

# ресурсы: звуки, иконки, манифест моделей, модели ru/en/uk + VAD + tinypar + tinylid
cp -R apps/macos/Resources/sounds apps/macos/Resources/ru.lproj apps/macos/Resources/en.lproj "$APP/Contents/Resources/"
cp apps/macos/Resources/TrayIdle.png apps/macos/Resources/TrayIdle@2x.png apps/macos/Resources/models-manifest.json "$APP/Contents/Resources/"
[ -f apps/macos/Resources/AppIcon.icns ] && cp apps/macos/Resources/AppIcon.icns "$APP/Contents/Resources/"
mkdir -p "$APP/Contents/Resources/models"
for f in en-ru-uk.tzf silero_vad.onnx tinypar.tpar tinylid.bin; do
  [ -f "$MODELS_SRC/$f" ] || { echo "!! нет $MODELS_SRC/$f (запусти fetch-models.sh)"; exit 1; }
  cp "$MODELS_SRC/$f" "$APP/Contents/Resources/models/$f"
done
# Sparkle: без XPC-сервисов (приложение не в песочнице)
cp -R "$FW" "$APP/Contents/Frameworks/"
rm -rf "$APP/Contents/Frameworks/Sparkle.framework/Versions/B/XPCServices" "$APP/Contents/Frameworks/Sparkle.framework/XPCServices"

ATS=""; [ "$AUTO_INSTALL" = "1" ] && ATS='<key>SUAutomaticallyUpdate</key><true/><key>SUAllowsAutomaticUpdates</key><true/>'   # только тестовая копия
[ "$ATS_LOCAL" = "1" ] && ATS='<key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/></dict><key>SUAutomaticallyUpdate</key><true/><key>SUAllowsAutomaticUpdates</key><true/>'
cat > "$APP/Contents/Info.plist" <<PL
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
<key>CFBundleName</key><string>Dictator</string>
<key>CFBundleDisplayName</key><string>Dictator</string>
<key>CFBundleExecutable</key><string>Dictator</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>$BUILD</string>
<key>CFBundleShortVersionString</key><string>$VERSION</string>
<key>LSMinimumSystemVersion</key><string>15.0</string>
<key>LSUIElement</key><true/>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleLocalizations</key><array><string>en</string><string>ru</string></array>
<key>NSMicrophoneUsageDescription</key><string>Dictator records your speech for local recognition. Audio never leaves this Mac.</string>
<key>NSHighResolutionCapable</key><true/>
<key>CFBundleDocumentTypes</key><array><dict>
<key>CFBundleTypeName</key><string>Audio and video</string>
<key>CFBundleTypeRole</key><string>Viewer</string>
<key>LSHandlerRank</key><string>Alternate</string>
<key>LSItemContentTypes</key><array><string>public.audio</string><string>public.movie</string><string>public.audiovisual-content</string></array>
</dict></array>
<key>SUFeedURL</key><string>$FEED_URL</string>
<key>SUPublicEDKey</key><string>$PUBKEY</string>
<key>SUEnableAutomaticChecks</key><true/>
<key>SUScheduledCheckInterval</key><integer>86400</integer>
<key>SUEnableSystemProfiling</key><false/>
$ATS
</dict></plist>
PL
# подпись изнутри наружу, одной и той же identity
SF="$APP/Contents/Frameworks/Sparkle.framework/Versions/B"
for p in "$SF/Autoupdate" "$SF/Updater.app" "$APP/Contents/Frameworks/Sparkle.framework"; do codesign --force -s "$IDENT" "${SIGN_OPTS[@]}" "$p" 2>&1 | grep -v "replacing existing" || true; done
codesign --force -s "$IDENT" "${SIGN_OPTS[@]}" "${ENT[@]}" --identifier "$BUNDLE_ID" "$APP" 2>&1 | grep -v "replacing existing" || true
codesign --verify --deep --strict "$APP" && echo "подпись цела"
codesign -d -r- "$APP" 2>&1 | grep designated
echo "Dictator $VERSION (build $BUILD), feed: $FEED_URL"
if [ $NOTARIZE -eq 1 ]; then
  # Нужен Developer ID и профиль notarytool (xcrun notarytool store-credentials). Порядок: .app → zip → submit → staple .app;
  # DMG собирается ПОСЛЕ (с застейпленным .app), подписывается, нотаризуется и стейплится отдельно (scripts/make-dmg.sh).
  [ $DEVID -eq 1 ] || { echo "!! --notarize требует Developer ID"; exit 1; }
  : "${NOTARY_PROFILE:?задай NOTARY_PROFILE (xcrun notarytool store-credentials)}"
  rm -f build/notarize.zip; ditto -c -k --keepParent "$APP" build/notarize.zip
  xcrun notarytool submit build/notarize.zip --keychain-profile "$NOTARY_PROFILE" --wait
  xcrun stapler staple "$APP"
fi
if [ $INSTALL -eq 1 ]; then
  pkill -x Dictator 2>/dev/null || true; sleep 0.5
  rm -rf /Applications/Dictator.app; cp -R "$APP" /Applications/Dictator.app
  open /Applications/Dictator.app
fi
