import { readFileSync } from 'node:fs';
import { defineConfig } from 'vite';

export default defineConfig({
  clearScreen: false,
  define: {
    __EDITOR_SCRIPTS__: readFileSync(
      new URL('./.rust-assets/editor/manifest.json', import.meta.url),
      'utf8',
    ),
  },
  publicDir: '.rust-assets',
  server: {
    host: '127.0.0.1',
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  build: {
    target: 'safari16',
    modulePreload: false,
  },
});
