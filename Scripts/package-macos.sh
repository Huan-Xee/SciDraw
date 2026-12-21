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
samples="SciDraw-$version-Examples"
mount="$work/mount"
mounted=false
cleanup() {
  # Do not remove a mount point if macOS could not detach it.
  if "$mounted"; then hdiutil detach "$mount" || return; fi
  rm -rf -- "$work"
}
trap cleanup EXIT

# Render the two resolutions for Finder. dmgbuild combines them into a hidden TIFF.
if ! command -v rsvg-convert >/dev/null; then
  echo '生成安装背景需要 rsvg-convert（brew install librsvg）。' >&2
  exit 1
fi
rsvg-convert Scripts/dmg/install.svg -o "$work/install.png"
rsvg-convert --zoom 2 Scripts/dmg/install.svg -o "$work/install@2x.png"
python3 -m pip --disable-pip-version-check install --quiet --no-compile \
  --target "$work/tools" --only-binary=:all: --require-hashes -r Scripts/dmg/requirements.txt
PYTHONPATH="$work/tools" python3 -m dmgbuild -s Scripts/dmg/settings.py \
  -D "app=$app" -D "background=$work/install.png" "Install SciDraw" "$work/$base.dmg"

# Check the finished, read-only image before replacing any output.
hdiutil verify "$work/$base.dmg"
mkdir "$mount"
hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$mount" "$work/$base.dmg"
mounted=true
test -s "$mount/.background.tiff"
PYTHONPATH="$work/tools" python3 Scripts/dmg/verify.py "$mount" "$version"
codesign --verify --deep --strict "$mount/SciDraw.app"
diff -qr "$app" "$mount/SciDraw.app"
hdiutil detach "$mount"
mounted=false

# Keep the original examples and guide available without cluttering the installer.
mkdir "$work/$samples"
install -m644 resources/Install.zh-Hans.txt "$work/$samples/安装与使用.txt"
install -m644 docs/verification/v08/publication.scidraw "$work/$samples/双分支模型示例.scidraw"
install -m644 resources/examples/science.scidraw "$work/$samples/科研绘图示例（合成数据）.scidraw"
install -m644 resources/examples/structure.scidraw "$work/$samples/structure.scidraw"
install -m644 resources/examples/measurements.xlsx "$work/$samples/测量数据示例.xlsx"
install -m644 resources/examples/measurements.csv "$work/$samples/测量数据示例.csv"
# Mark Chinese filenames as UTF-8 so readers outside macOS decode them too.
python3 -m zipfile -c "$work/$samples.zip" "$work/$samples"
unzip -tq "$work/$samples.zip"
python3 -m zipfile -e "$work/$samples.zip" "$work/portable"
ditto -x -k "$work/$samples.zip" "$work/native"
diff -qr "$work/$samples" "$work/portable/$samples"
diff -qr "$work/$samples" "$work/native/$samples"
(cd "$work" && shasum -a 256 "$base.dmg" > "$base.dmg.sha256" && shasum -a 256 -c "$base.dmg.sha256")
mv "$work/$base.dmg" "$work/$base.dmg.sha256" "$work/$samples.zip" "$output/"
printf '完成打包  %s\n示例与说明  %s\n' "$output/$base.dmg" "$output/$samples.zip"
