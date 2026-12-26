#!/bin/sh
# Construit FS Plus pour macOS : fsplus.dylib, le lanceur et FS Plus.app (dans dist/).
# À lancer sur un Mac avec Rust (cibles wasm32-unknown-unknown, aarch64-apple-darwin,
# x86_64-apple-darwin), wasm-bindgen-cli 0.2.100, Node.js et les outils Xcode.
set -eu
cd "$(dirname "$0")/.."
ROOT="$(pwd)"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' loader/Cargo.toml | head -n 1)"
MAC_VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' mac/Cargo.toml | head -n 1)"
if [ "$VERSION" != "$MAC_VERSION" ]; then
  echo "ECHEC : la version de mac/Cargo.toml ($MAC_VERSION) differe de loader/Cargo.toml ($VERSION)"
  exit 1
fi
BUILD="${VERSION%%-*}"
OUT="$ROOT/dist/mac"
APP="$OUT/FS Plus.app"

# 1. Page (WebAssembly converti en JavaScript), comme sous Windows.
cargo build --manifest-path glass/Cargo.toml --target wasm32-unknown-unknown --release
if [ ! -d node_modules ]; then
  npm install --no-audit --no-fund
fi
mkdir -p glass/pkg
node tools/convert.mjs strip glass/target/wasm32-unknown-unknown/release/glass.wasm glass/pkg/glass.raw.wasm
wasm-bindgen --target no-modules --no-typescript --out-dir glass/pkg --out-name glass glass/pkg/glass.raw.wasm
node tools/convert.mjs js glass/pkg/glass_bg.wasm glass/pkg/glass_module.js

# 2. Addon universel (Apple Silicon et Intel), signé ad-hoc comme dyld l'exige sur arm64.
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --manifest-path mac/Cargo.toml --release --target "$target"
done
mkdir -p "$OUT" dist
lipo -create \
  mac/target/aarch64-apple-darwin/release/libfsplus.dylib \
  mac/target/x86_64-apple-darwin/release/libfsplus.dylib \
  -output "$OUT/fsplus.dylib"
codesign --force --sign - "$OUT/fsplus.dylib"
cp "$OUT/fsplus.dylib" dist/fsplus.dylib

# 3. Lanceur universel.
mkdir -p "$OUT/launcher"
clang -arch arm64 -arch x86_64 -O2 -Wall -Wextra -o "$OUT/launcher/launcher" mac/launcher/launcher.c
codesign --force --sign - "$OUT/launcher/launcher"

# 4. Application FS Plus.app.
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
sed -e "s/__VERSION__/$VERSION/g" -e "s/__BUILD__/$BUILD/g" \
  "mac/pack/FS Plus.app/Contents/Info.plist" > "$APP/Contents/Info.plist"
cp "mac/pack/FS Plus.app/Contents/MacOS/fsplus" "$APP/Contents/MacOS/fsplus"
chmod +x "$APP/Contents/MacOS/fsplus"
cp "$OUT/fsplus.dylib" "$APP/Contents/Resources/fsplus.dylib"
cp "$OUT/launcher/launcher" "$APP/Contents/Resources/launcher"
chmod +x "$APP/Contents/Resources/launcher"
if ! codesign --force --sign - "$APP" 2>/dev/null; then
  echo "note : FS Plus.app reste non signee (ouverture par clic droit > Ouvrir)"
fi

# 5. Image disque.
STAGE="$OUT/dmg"
rm -rf "$STAGE" "$OUT/FS-Plus-macOS.dmg"
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
cp mac/pack/README.txt "$STAGE/LISEZ-MOI.txt"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "FS Plus" -srcfolder "$STAGE" -ov -format UDZO "$OUT/FS-Plus-macOS.dmg"
rm -rf "$STAGE"

echo "version $VERSION prete : dist/fsplus.dylib et dist/mac/FS-Plus-macOS.dmg"
