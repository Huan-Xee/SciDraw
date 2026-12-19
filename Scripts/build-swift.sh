#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
swift build -c release
bin="$(swift build -c release --show-bin-path)"
app="$PWD/dist/SciDraw-Swift.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources/Web"
install -m755 "$bin/SciDrawApp" "$bin/scidraw" "$contents/MacOS/"
install -m644 resources/Info.plist "$contents/"
install -m644 resources/SciDraw.icns resources/examples/{geology,paper-demo}.scidrawpack "$contents/Resources/"
install -m644 resources/ShapeNotices.txt "$contents/Resources/"
install -m644 Web/{geometry.js,common-shapes.js,shape-data.js,library.js,paper-prompt.js,document.js,alignment.js,grid.js,app.js,app.css,index.html} "$contents/Resources/Web/"
plutil -lint "$contents/Info.plist"
codesign --force --sign - --timestamp=none "$contents/MacOS/scidraw"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --deep --strict "$app"
"$contents/MacOS/scidraw" help --json > /dev/null
printf '完成构建  %s\n' "$app"
