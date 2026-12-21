'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { call } = require('./canvas-runtime.cjs');
const { drawing } = require('./canvas-fixture.cjs');

// Width and height are independently rounded to the nearest 0.001 mm.
function checkRatio(frame, w, h, label) {
  assert.ok(Math.abs(frame.w * h - frame.h * w) <= (w + h) * 0.0005 + 1e-9, label);
}

test('全图库四向拖绘保持比例约束，Shift 可临时反转，预览与提交尺寸一致', () => {
  const board = { id: 'b1', widthMm: 156, heightMm: 96 };
  const doc = { boards: [board], nodes: [], edges: [], order: [] };
  const cases = [
    [[111, 65], false, 0],
    [[45, 31], true, 0],
    [[111, 31], false, 2.5],
    [[45, 65], true, 5],
  ];
  const seen = new Set();
  for (let offset = 0; ; ) {
    const page = call('ShapeLibrary.labels', offset);
    if (!page.length) break;
    offset += page.length;
    for (const [slug] of page) {
      const type = 'core.lib-' + slug;
      const card = call('ShapeLibrary.get', type);
      const locked = call('constrained', card);
      seen.add(type);
      for (const [end, shift, grid] of cases) {
        const label = `${type} → ${end} Shift=${shift} grid=${grid}`;
        const g = call('gesture.sketch', doc, card, [78, 48], end, 4, false, grid, shift);
        assert.ok(g && g.w > 0 && g.h > 0 && g.x >= 0 && g.y >= 0, label);
        assert.ok(g.x + g.w <= board.widthMm + 0.001 && g.y + g.h <= board.heightMm + 0.001, label);
        assert.equal(g.locked, locked !== shift, label);
        if (g.locked) checkRatio(g, ...card.sizeMm, label);
        else if (!grid) assert.deepEqual([g.w, g.h], [33, 17], label);
        assert.equal(g.ops[0].type, type, label);
        assert.deepEqual(g.ops[0].atMm, [g.x, g.y], label);
        assert.deepEqual(g.ops[1].patch, { w: g.w, h: g.h }, label);
      }
    }
  }
  assert.equal(seen.size, 12751);
});

// Project the opposite corner or side midpoint independently of the WASM renderer.
function opposite(node, handle) {
  const { x, y, w, h } = node.frameMm;
  const angle = node.rotationDeg * Math.PI / 180;
  const sign = { 0: 1, 1: -1, m: 0 };
  const dy = sign[handle[1]] * h / 2 * (node.flipY ? -1 : 1);
  const dx = sign[handle[0]] * w / 2 * (node.flipX ? -1 : 1) + dy * Math.tan(node.skewDeg * Math.PI / 180);
  return [
    x + w / 2 + dx * Math.cos(angle) - dy * Math.sin(angle),
    y + h / 2 + dx * Math.sin(angle) + dy * Math.cos(angle),
  ];
}

test('旋转、倾斜和翻转叠加时八个缩放柄保持对侧锚点，位置锁阻止缩放', () => {
  const doc = drawing();
  const node = doc.nodes[0];
  node.frameMm = { x: 37, y: 24, w: 25, h: 12 };
  const pairs = [[false, false], [false, true], [true, false], [true, true]];
  function checkHandles(rotationDeg, skewDeg, flipX, flipY) {
    Object.assign(node, { rotationDeg, skewDeg, flipX, flipY });
    for (const corner of ['00', '01', '10', '11', '0m', '1m', 'm0', 'm1']) {
      const [x, y] = opposite(node, corner);
      for (const [lockAspect, shift] of pairs) {
        const t = { mode: 'resize', key: node.id, corner, raw: { dx: 2, dy: -1 }, shift };
        const label = JSON.stringify({ rotationDeg, skewDeg, flipX, flipY, corner, lockAspect, shift });
        node.lockAspect = lockAspect;
        node.locks.position = false;
        const result = call('gesture.drag', doc, t, 4, false, 0);
        const resized = result.doc.nodes[0];
        const [u, v] = opposite(resized, corner);
        assert.ok(Math.abs(x - u) <= 0.000501 && Math.abs(y - v) <= 0.000501, label);
        assert.equal(result.locked, lockAspect !== shift, label);
        if (result.locked) checkRatio(resized.frameMm, 25, 12, label);
        const frame = resized.frameMm;
        assert.deepEqual(result.ops[0].atMm, [frame.x, frame.y], label);
        assert.deepEqual(result.ops[1].patch, { w: frame.w, h: frame.h }, label);
        node.locks.position = true;
        assert.equal(call('gesture.drag', doc, t, 4, false, 0), null, label);
      }
    }
  }
  for (const rotation of [-180, -67, 0, 27, 90, 175]) {
    for (const skew of [-65, -20, 0, 22, 65]) {
      for (const flips of pairs) checkHandles(rotation, skew, ...flips);
    }
  }
});
