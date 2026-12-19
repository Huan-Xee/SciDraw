#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
swift build
swift test
node --test Tests/document.test.cjs Tests/alignment.test.cjs Tests/grid.test.cjs Tests/library.test.cjs
python3 Scripts/test-prompt.py
testdir="$(mktemp -d /private/tmp/scidraw-acceptance.XXXXXXXX)"
printf '使用独立测试目录  %s\n' "$testdir"
.build/debug/SciDrawApp --integration "$testdir"
if python3 -c 'import jsonschema' 2>/dev/null; then
  python3 packages/contracts/verify_storage.py "$testdir"/*.scidraw
  python3 packages/contracts/verify_protocol.py
else
  printf '未安装 jsonschema，跳过独立的 Schema 检查。\n'
fi
printf '验收输出  %s\n' "$testdir"
