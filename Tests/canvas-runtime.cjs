const fs = require('node:fs');
const path = require('node:path');
const { bindCanvas } = require('../apps/desktop/src/editor/runtime.ts');
const wasmPath = path.join(__dirname, '../target/wasm32-unknown-unknown/release/scidraw_canvas.wasm');
const call = bindCanvas(new WebAssembly.Instance(new WebAssembly.Module(fs.readFileSync(wasmPath))));
const Alignment = Object.fromEntries(
  ['point', 'bounds', 'insert', 'move'].map((name) => [
    name,
    (...args) => call('alignment.' + name, ...args),
  ]),
);
module.exports = { call, Alignment };
