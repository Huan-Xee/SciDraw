// An explicit production allowlist keeps legacy graphics code and fixtures
// out of both Vite and the Tauri application bundle.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
const root = new URL('../../../', import.meta.url);
const assets = new URL('../.rust-assets/public/editor/', import.meta.url);
execFileSync(
  'cargo',
  ['build', '--locked', '--release', '--target', 'wasm32-unknown-unknown', '-p', 'scidraw-canvas'],
  {
    stdio: 'inherit',
    cwd: fileURLToPath(root),
  },
);
mkdirSync(assets, { recursive: true });
copyFileSync(new URL('resources/mathjax/tex-svg.js', root), new URL('tex-svg.js', assets));
copyFileSync(
  new URL('target/wasm32-unknown-unknown/release/scidraw_canvas.wasm', root),
  new URL('scidraw_canvas.wasm', assets),
);
