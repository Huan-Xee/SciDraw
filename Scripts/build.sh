#!/bin/bash
# Build a self-contained macOS distribution.
set -euo pipefail
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null; then source "$HOME/.cargo/env"; fi
if ! test -x apps/desktop/node_modules/.bin/vite; then
  npm --prefix apps/desktop ci --prefer-offline --no-audit --no-fund
fi
npm --prefix apps/desktop run build
cargo build --release --locked -p scidraw-desktop -p scidraw-cli
bin="$PWD/target/release"
app="${SCIDRAW_PRODUCT_DIR:-$PWD/dist}/SciDraw.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"
install -m755 "$bin/scidraw-desktop" "$bin/scidraw" "$contents/MacOS/"
install -m644 resources/Info.plist "$contents/"
install -m644 resources/mathjax/LICENSE "$contents/Resources/MathJax-LICENSE.txt"
install -m644 resources/SciDraw.icns resources/GeometryNotices.txt resources/ShapeNotices.txt "$contents/Resources/"
install -m644 resources/examples/{geology,paper-demo}.scidrawpack "$contents/Resources/"
for source in resources/localizations/*.lproj; do
  dest="$contents/Resources/${source##*/}"
  mkdir -p "$dest"
  plutil -lint "$source/InfoPlist.strings"
  install -m644 "$source/InfoPlist.strings" "$dest/"
done
plist="$contents/Info.plist"
config=apps/desktop/src-tauri/tauri.conf.json
plutil -replace CFBundleIdentifier -string "$(plutil -extract identifier raw "$config")" "$plist"
plutil -replace CFBundleExecutable -string scidraw-desktop "$plist"
plutil -replace CFBundleDisplayName -string "SciDraw" "$plist"
plutil -replace CFBundleShortVersionString -string "$(plutil -extract version raw "$config")" "$plist"
test "$(plutil -extract CFBundleVersion raw "$plist")" -gt 0
plutil -lint "$plist"
codesign --force --sign - --timestamp=none "$contents/MacOS/scidraw"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --deep --strict "$app"
"$contents/MacOS/scidraw" help --json >/dev/null
printf '完成构建  %s\n' "$app"
find "$app" -type f -exec stat -f '%z' {} + | awk '{bytes+=$1} END {printf "应用文件合计  %.2f MB (%.2f MiB)\n",bytes/1000000,bytes/1048576}'
