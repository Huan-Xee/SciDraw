#!/bin/bash
# Run in a macOS desktop session. Uses test-only IPC instances and pasteboards.
set -euo pipefail
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null; then source "$HOME/.cargo/env"; fi
if ! test -x apps/desktop/node_modules/.bin/vite; then
  npm --prefix apps/desktop ci --prefer-offline --no-audit --no-fund
fi
npm --prefix apps/desktop test
node --test Tests/*.test.cjs
SCIDRAW_RUST_CANVAS=1 node --test Tests/alignment.test.cjs Tests/grid.test.cjs
python3 Scripts/test-prompt.py
if python3 -c 'import jsonschema' 2>/dev/null; then
  python3 packages/contracts/verify_storage.py
  python3 packages/contracts/verify_protocol.py
fi
if [[ "${SCIDRAW_LEGACY_TESTS:-0}" == 1 ]]; then
  swift build --product scidraw
  swift test
  export SCIDRAW_TEST_LEGACY_CLI="$PWD/.build/debug/scidraw"
elif test -x dist/SciDraw-Swift.app/Contents/MacOS/scidraw; then
  export SCIDRAW_TEST_LEGACY_CLI="$PWD/dist/SciDraw-Swift.app/Contents/MacOS/scidraw"
fi
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --locked -p scidraw-desktop -p scidraw-cli
target/debug/scidraw-desktop --qa-ui
target/debug/scidraw-desktop --qa-handoff
target/debug/scidraw-desktop --qa-workspace
target/debug/scidraw-desktop --qa-publish
target/debug/scidraw-desktop --qa-production
printf '已完成 Rust、前端、渲染、兼容性、实窗与接力测试。\n'
