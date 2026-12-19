// An explicit production allowlist keeps legacy graphics code and fixtures
// out of both Vite and the Tauri application bundle.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
const root = new URL('../../../', import.meta.url);
const assets = new URL('../.rust-assets/editor/', import.meta.url);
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
const files = {
  'equations.css': 'Web/equations.css',
  'packstudio.css': 'Web/packstudio.css',
  'studio.css': 'Web/studio.css',
  'app.css': 'Web/app.css',
  'arrange.css': 'Web/arrange.css',
  'paper-prompt.js': 'Web/paper-prompt.js',
  'grid-view.js': 'apps/desktop/editor/grid-view.js',
  'interaction.js': 'apps/desktop/editor/interaction.js',
  'workspace.js': 'apps/desktop/editor/workspace.js',
  'arrange.js': 'apps/desktop/editor/arrange.js',
  'equations.js': 'apps/desktop/editor/equations.js',
  'packstudio.js': 'apps/desktop/editor/packstudio.js',
  'composition.js': 'apps/desktop/editor/composition.js',
  'studio.js': 'apps/desktop/editor/studio.js',
  'scidraw_canvas.wasm': 'target/wasm32-unknown-unknown/release/scidraw_canvas.wasm',
};
for (const [name, file] of Object.entries(files)) copyFileSync(new URL(file, root), new URL(name, assets));
const scripts = Object.keys(files).filter((name) => name.endsWith('.js'));
writeFileSync(new URL('manifest.json', assets), JSON.stringify(scripts));
