'use strict';

// Run from the project root, with the same release WASM as the desktop tests.
// cargo build --offline --release --locked --target wasm32-unknown-unknown -p scidraw-canvas
// node Scripts/benchmark-canvas.cjs
const assert = require('node:assert/strict');
const { performance } = require('node:perf_hooks');
const { call } = require('../Tests/canvas-runtime.cjs');
const { linkedBoard } = require('../Tests/canvas-fixture.cjs');

const doc = linkedBoard();
const warmup = 5;
const frames = 60;

function measure(action) {
  const incremental = action === 'gesture.patch';
  const t = { mode: 'move', ids: ['n0'], raw: { dx: 0, dy: 2 } };
  const times = [];
  let result;
  try {
    for (let i = 0; i < warmup + frames; i++) {
      t.raw.dx = (i % 11) - 3;
      const input = incremental && i > 0 ? null : doc;
      const start = performance.now();
      result = call(action, input, t, 4, true, 0, t.ids, false, null);
      const elapsed = performance.now() - start;
      assert.ok(result.artwork);
      if (i >= warmup) times.push(elapsed);
    }
  } finally {
    if (incremental) call('gesture.finish');
  }
  times.sort((a, b) => a - b);
  const median = (times[frames / 2 - 1] + times[frames / 2]) / 2;
  const p95 = times[Math.ceil(frames * 0.95) - 1];
  const bytes = Buffer.byteLength(JSON.stringify(result));
  console.log(`${action}  中位 ${median.toFixed(3)} ms  P95 ${p95.toFixed(3)} ms  末帧 JSON ${bytes} B`);
  return result;
}

console.log(
  `Node ${process.version} + WASM  ${doc.nodes.length} 图元  ${doc.edges.length} 条边  智能吸附  预热 ${warmup} 帧  采样 ${frames} 帧`,
);
console.log('计时包含桥接、序列化和图形计算，不包含浏览器排版及绘制。');
const full = measure('gesture.preview');
const patch = measure('gesture.patch');
assert.deepEqual(patch.ops, full.ops);
assert.deepEqual(patch.artwork.bounds, full.artwork.bounds);
assert.deepEqual(
  patch.artwork.moved.map(([id]) => id),
  ['n0'],
);
assert.deepEqual(
  patch.artwork.edges.map(([id]) => id),
  ['e0'],
);

// Same release kernel and projection as desktop. This step includes preparing
// the selected frames, but deliberately excludes WebKit DOM and paint.
const { selectionFrames } = require('../apps/desktop/src/editor/scene.ts');
function selection(incremental) {
  const elapsed = [];
  let result;
  for (let i = 0; i < warmup + frames; i++) {
    const ids = ['n' + i];
    const before = ['n' + (i - 1)];
    const start = performance.now();
    result = incremental
      ? call('art.selection', selectionFrames(doc, ids), ids, 4, false, null, before, 4)
      : call('art.draw', doc, ids, 4, false, null);
    const duration = performance.now() - start;
    if (i >= warmup) elapsed.push(duration);
  }
  elapsed.sort((a, b) => a - b);
  const median = (elapsed[frames / 2 - 1] + elapsed[frames / 2]) / 2;
  const p95 = elapsed[Math.ceil(frames * 0.95) - 1];
  console.log(
    `${incremental ? 'art.selection' : 'art.draw'}  单节点选区  中位 ${median.toFixed(3)} ms  P95 ${p95.toFixed(3)} ms  末帧 JSON ${Buffer.byteLength(JSON.stringify(result))} B`,
  );
  return result;
}
const whole = selection(false);
const focused = selection(true);
assert.deepEqual(whole.bounds, focused.bounds);
assert.equal(focused.edges.length, 0);
assert.ok(whole.markup.endsWith(`<g data-grips="">${focused.handles}</g></g>`));
