#!/bin/bash
# Use --no-gui for CI. The default also runs ten isolated desktop scenarios.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $# -gt 1 || ($# -eq 1 && $1 != --no-gui) ]]; then
  printf 'Usage: %s [--no-gui]\n' "$0" >&2
  exit 2
fi
if ! command -v cargo >/dev/null; then source "$HOME/.cargo/env"; fi
python3 Scripts/check-versions.py
# The standalone palette tools have their own lockfile but share versioned crates.
cargo tree --locked --manifest-path tools/scidraw-dev/Cargo.toml --depth 0
if ! test -x apps/desktop/node_modules/.bin/vite; then
  npm --prefix apps/desktop ci --prefer-offline --no-audit --no-fund
fi
npm --prefix apps/desktop test
node --experimental-strip-types --test Tests/*.test.cjs
SCIDRAW_RUST_CANVAS=1 node --experimental-strip-types --test Tests/alignment.test.cjs Tests/grid.test.cjs
python3 Scripts/test-prompt.py
if python3 -c 'import jsonschema' 2>/dev/null; then
  python3 packages/contracts/verify_storage.py docs/verification/{macos,windows}/*.scidraw
  python3 packages/contracts/verify_protocol.py
elif [[ ${GITHUB_ACTIONS:-} == true ]]; then
  echo 'Missing jsonschema in CI' >&2
  exit 1
fi
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --locked -p scidraw-desktop -p scidraw-cli
if [[ ${1:-} == --no-gui ]]; then
  printf '已完成非图形检查和桌面程序构建。\n'
  exit 0
fi
target/debug/scidraw-desktop --qa-ui
target/debug/scidraw-desktop --qa-handoff
target/debug/scidraw-desktop --qa-workspace
target/debug/scidraw-desktop --qa-languages
target/debug/scidraw-desktop --qa-settings
target/debug/scidraw-desktop --qa-design
target/debug/scidraw-desktop --qa-agent
target/debug/scidraw-desktop --qa-publish
target/debug/scidraw-desktop --qa-production
target/debug/scidraw-desktop --qa-figures
printf '已完成 Rust、前端、渲染、兼容性、实窗与接力测试。\n'
