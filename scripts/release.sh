#!/usr/bin/env bash
# Új kiadás: aláírt telepítő + latest.json feltöltése a GitHub Releases-be.
# Használat:  scripts/release.sh "Mi változott (rövid leírás)"
# Előtte a verziót át kell írni: src-tauri/tauri.conf.json és src-tauri/Cargo.toml.
# Kell hozzá: gh (bejelentkezve), a privát aláíró kulcs (alapból ~/.tauri/poe2-build-helper.key).
set -euo pipefail
cd "$(dirname "$0")/.."

REPO="shiroiidesu/poe2-build-helper"
NOTES="${1:-Hibajavítások és fejlesztések}"
KEY="${TAURI_KEY_FILE:-$HOME/.tauri/poe2-build-helper.key}"
VER=$(node -p "require('./src-tauri/tauri.conf.json').version")
TAG="v$VER"

export TAURI_SIGNING_PRIVATE_KEY="$(cat "$KEY")"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
npm run build

TARGET=$(cargo metadata --format-version 1 --no-deps --manifest-path src-tauri/Cargo.toml | node -p "JSON.parse(require('fs').readFileSync(0)).target_directory")
NSIS="$TARGET/release/bundle/nsis"
SRC="$NSIS/PoE2 Build Helper_${VER}_x64-setup.exe"
OUT="dist/release-$VER"
ASSET="PoE2-Build-Helper_${VER}_x64-setup.exe"
mkdir -p "$OUT"
cp "$SRC" "$OUT/$ASSET"
cp "$SRC.sig" "$OUT/$ASSET.sig"

node - "$VER" "$NOTES" "$(cat "$OUT/$ASSET.sig")" "https://github.com/$REPO/releases/download/$TAG/$ASSET" > "$OUT/latest.json" <<'EOF'
const [ver, notes, sig, url] = process.argv.slice(2);
console.log(JSON.stringify({
  version: ver, notes, pub_date: new Date().toISOString(),
  platforms: { 'windows-x86_64': { signature: sig, url } },
}, null, 2));
EOF

gh release create "$TAG" --repo "$REPO" --title "PoE2 Build Helper $VER" --notes "$NOTES" \
  "$OUT/$ASSET" "$OUT/$ASSET.sig" "$OUT/latest.json"
echo "Kész: https://github.com/$REPO/releases/tag/$TAG"
