#!/bin/bash
# Package the verified app without modifying it or publishing anything online.
set -euo pipefail
cd "$(dirname "$0")/.."
output="${SCIDRAW_PRODUCT_DIR:-$PWD/dist}"
app="$output/SciDraw.app"
version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
test "$version" = "$(plutil -extract version raw apps/desktop/src-tauri/tauri.conf.json)"
arch=$(lipo -archs "$app/Contents/MacOS/scidraw-desktop")
test "$arch" = arm64
codesign --verify --deep --strict "$app"
base="SciDraw-$version-macOS-$arch"
work=$(mktemp -d "${TMPDIR:-/tmp}/scidraw-image.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
mkdir "$work/files"
ditto "$app" "$work/files/SciDraw.app"
ln -s /Applications "$work/files/Applications"
install -m644 resources/Install.zh-Hans.txt "$work/files/安装与使用.txt"
install -m644 docs/verification/v08/publication.scidraw "$work/files/双分支模型示例.scidraw"
install -m644 resources/examples/science.scidraw "$work/files/科研绘图示例（合成数据）.scidraw"
install -m644 resources/examples/measurements.xlsx "$work/files/测量数据示例.xlsx"
install -m644 resources/examples/measurements.csv "$work/files/测量数据示例.csv"
hdiutil create -volname "SciDraw $version" -format UDZO -fs HFS+ -srcfolder "$work/files" "$work/$base.dmg"
hdiutil verify "$work/$base.dmg"
mv "$work/$base.dmg" "$output/"
(cd "$output" && shasum -a 256 "$base.dmg" > "$base.dmg.sha256" && shasum -a 256 -c "$base.dmg.sha256")
printf '完成打包  %s\n' "$output/$base.dmg"
