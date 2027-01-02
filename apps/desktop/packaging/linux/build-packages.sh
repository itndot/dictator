#!/bin/bash
# Builds a .deb and an AppImage from a release binary.
#   packaging/linux/build-packages.sh <version e.g. 0.4.2-beta.7> <models-dir> <out-dir>
set -euo pipefail
VER="$1"; MODELS="$2"; OUT="$3"
HERE="$(cd "$(dirname "$0")" && pwd)"; DESK="$(cd "$HERE/../.." && pwd)"; ROOT="$(cd "$DESK/../.." && pwd)"
MACHINE="$(uname -m)"
case "$MACHINE" in x86_64) DEBARCH=amd64 ;; aarch64) DEBARCH=arm64 ;; *) echo "unsupported arch $MACHINE"; exit 1 ;; esac
BIN="$DESK/target/release/dictator"
mkdir -p "$OUT"; OUT="$(cd "$OUT" && pwd)"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

fill_tree() { # $1 = prefix dir (…/usr)
  install -Dm755 "$BIN" "$1/bin/dictator"
  for f in en-ru-uk.tzf silero_vad.onnx tinypar.tpar tinylid.bin; do install -Dm644 "$MODELS/$f" "$1/share/dictator/models/$f"; done
  install -Dm644 "$HERE/dictator.desktop" "$1/share/applications/dictator.desktop"
  install -Dm644 "$DESK/assets/icon-256.png" "$1/share/icons/hicolor/256x256/apps/dictator.png"
  install -Dm644 "$ROOT/LICENSE" "$1/share/doc/dictator/copyright"
  install -Dm644 "$ROOT/NOTICE" "$1/share/doc/dictator/NOTICE"
  install -Dm644 "$DESK/assets/OFL.txt" "$1/share/doc/dictator/NotoSans-OFL.txt"
}

# ── .deb ──
DEB="$STAGE/deb"
fill_tree "$DEB/usr"
mkdir -p "$DEB/DEBIAN"
SIZE=$(du -sk "$DEB/usr" | cut -f1)
cat > "$DEB/DEBIAN/control" <<CTL
Package: dictator
Version: ${VER/-/\~}
Section: utils
Priority: optional
Architecture: $DEBARCH
Installed-Size: $SIZE
Depends: libc6, libasound2t64 | libasound2, libxkbcommon0, libxkbcommon-x11-0, libxcb1
Recommends: libasound2-plugins, xdg-utils, libdbus-1-3
Suggests: wtype, wl-clipboard, ydotool, libnotify-bin, ffmpeg
Maintainer: it&. <noreply@itndot.com>
Homepage: https://github.com/itndot/dictator
Description: local push-to-talk dictation
 Press a key, speak, press again: the text is pasted where the cursor is.
 Speech recognition runs on this computer (tinyasr); nothing is uploaded.
 Beta build: X11 sessions are fully supported, Wayland partially.
CTL
dpkg-deb --root-owner-group --build "$DEB" "$OUT/dictator_${VER/-/\~}_${DEBARCH}.deb" >/dev/null
echo "deb: $OUT/dictator_${VER/-/\~}_${DEBARCH}.deb"

# ── AppImage ──
APP="$STAGE/AppDir"
fill_tree "$APP/usr"
cp "$HERE/dictator.desktop" "$APP/dictator.desktop"
cp "$DESK/assets/icon-256.png" "$APP/dictator.png"
cat > "$APP/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/dictator" "$@"
RUN
chmod +x "$APP/AppRun"
TOOL="$STAGE/appimagetool"
curl -fsSL -o "$TOOL" "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$MACHINE.AppImage"
chmod +x "$TOOL"
ARCH="$MACHINE" "$TOOL" --appimage-extract-and-run --no-appstream "$APP" "$OUT/Dictator-${VER}-${MACHINE}.AppImage" >/dev/null
echo "appimage: $OUT/Dictator-${VER}-${MACHINE}.AppImage"
