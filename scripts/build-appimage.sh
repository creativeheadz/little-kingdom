#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
APPDIR="$DIST_DIR/LittleKingdom.AppDir"
OUT_APPIMAGE="$DIST_DIR/Little-Kingdom-x86_64.AppImage"
TOOL="$DIST_DIR/appimagetool-x86_64.AppImage"

cd "$ROOT_DIR"

BIN_PATH="${PREBUILT_BIN:-}"
if [[ -z "$BIN_PATH" ]]; then
  echo "==> Building release binary..."
  cargo build --release
  BIN_PATH="${CARGO_TARGET_DIR:-$ROOT_DIR/target}/release/little_kingdom"
fi

echo "==> Assembling AppDir from $BIN_PATH..."
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin"
mkdir -p "$APPDIR/usr/lib"
mkdir -p "$APPDIR/usr/share/little-kingdom"
mkdir -p "$APPDIR/usr/share/icons/hicolor/256x256/apps"
mkdir -p "$APPDIR/usr/share/icons/hicolor/scalable/apps"

cp "$BIN_PATH" "$APPDIR/usr/bin/little-kingdom"
chmod +x "$APPDIR/usr/bin/little-kingdom"
strip "$APPDIR/usr/bin/little-kingdom" || true
cp -r "$ROOT_DIR/assets" "$APPDIR/usr/share/little-kingdom/assets"

cp "$ROOT_DIR/packaging/little-kingdom.desktop" "$APPDIR/little-kingdom.desktop"
cp "$ROOT_DIR/packaging/little-kingdom.png" "$APPDIR/little-kingdom.png"
cp "$ROOT_DIR/packaging/little-kingdom.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/little-kingdom.png"
cp "$ROOT_DIR/packaging/little-kingdom.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/little-kingdom.svg"

for lib in libxkbcommon.so.0 libxkbcommon-x11.so.0; do
  path="$(ldconfig -p | awk -v l="$lib" '$1 == l && $2 ~ /x86-64/ {print $NF; exit}')"
  if [[ -n "${path:-}" && -f "$path" ]]; then
    cp -L "$path" "$APPDIR/usr/lib/$lib"
  fi
done

cat > "$APPDIR/AppRun" << 'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "$0")")"
export LD_LIBRARY_PATH="${HERE}/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export LITTLE_KINGDOM_ASSETS="${LITTLE_KINGDOM_ASSETS:-${HERE}/usr/share/little-kingdom/assets}"
exec "${HERE}/usr/bin/little-kingdom" "$@"
EOF
chmod +x "$APPDIR/AppRun"

if [[ ! -x "$TOOL" ]]; then
  echo "==> Downloading appimagetool..."
  curl -fsSL -o "$TOOL" "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
  chmod +x "$TOOL"
fi

echo "==> Packaging $OUT_APPIMAGE..."
rm -f "$OUT_APPIMAGE"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" "$APPDIR" "$OUT_APPIMAGE"
chmod +x "$OUT_APPIMAGE"

echo "==> Done: $OUT_APPIMAGE ($(du -h "$OUT_APPIMAGE" | cut -f1))"
