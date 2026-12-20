'use strict';

// Measurements in these fixtures are millimetres. Only unit and the snap
// tolerance are screen-dependent, so no browser or system display is needed.
const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');

const context = vm.createContext({});
for (const file of ['geometry.js', 'alignment.js']) {
  vm.runInContext(readFileSync(join(__dirname, 'reference', file), 'utf8'), context, { filename: file });
}
const Alignment = process.env.SCIDRAW_RUST_CANVAS ? require('./canvas-runtime.cjs').Alignment : vm.runInContext('Alignment', context);

function node(id, x, y, w, h, locked = false) {
  return { id, frameMm: { x, y, w, h }, locks: { position: locked } };
}
function board(...nodes) {
  return { boards: [{ widthMm: 300, heightMm: 240 }], nodes };
}
const start = node('moving', 22, 26, 16, 10);
const left = node('left', 74, 155, 38, 26);
const top = node('top', 180, 62, 36, 26);

function near(actual, expected) {
  assert.ok(Math.abs(actual - expected) < 0.00051, 'expected ' + expected + ' mm, got ' + actual);
}
function expectGuide(result, axis, kind = 'align') {
  assert.ok(
    result.guides.some((g) => g.axis === axis && g.kind === kind),
    'missing ' + axis + ' ' + kind + ' guide in ' + JSON.stringify(result),
  );
}
function expectPosition(doc, x, y, targetX, targetY, unit = 6, enabled = true) {
  const { x: x0, y: y0 } = doc.nodes.find((n) => n.id === 'moving').frameMm;
  const result = Alignment.move(doc, ['moving'], x - x0, y - y0, unit, enabled);
  near(x0 + result.dx, targetX);
  near(y0 + result.dy, targetY);
  return result;
}

test('不同尺寸图形可同时对齐两根轴的起边、中线、尾边和相邻边', () => {
  const doc = board(start, left, top);
  for (const [x, y] of [
    [74, 62],
    [85, 70],
    [96, 78],
    [112, 52],
  ]) {
    const r = expectPosition(doc, x + 0.45, y - 0.6, x, y);
    expectGuide(r, 'x');
    expectGuide(r, 'y');
  }
});

test('画板边缘和中心可吸附，画板内的自由位置保持不变', () => {
  const doc = board(start);
  for (const [x, y, tx, ty] of [
    [0.5, 0.7, 0, 0],
    [142.3, 114.4, 142, 115],
    [283.45, 229.5, 284, 230],
  ]) {
    const r = expectPosition(doc, x, y, tx, ty);
    expectGuide(r, 'x');
    expectGuide(r, 'y');
  }
  // A moving node must never stick to its own original position.
  const free = expectPosition(doc, 22.5, 26.5, 22.5, 26.5);
  assert.equal(free.guides.length, 0);
});

test('各缩放倍率在距离 6 屏幕像素时吸附，越界后立即自由移动', () => {
  const doc = board(start, left);
  for (const unit of [2, 4, 8, 16]) {
    for (const sign of [-1, 1]) {
      const at = 74 + (sign * 6) / unit;
      const justOutside = 74 + (sign * 6.25) / unit;
      const snap = expectPosition(doc, at, 40, 74, 40, unit);
      expectGuide(snap, 'x');
      assert.ok(snap.guides.every((g) => g.axis !== 'y'));
      assert.equal(expectPosition(doc, justOutside, 40, justOutside, 40, unit).guides.length, 0);
    }
  }
});

test('关闭开关和临时绕过都返回原始位移，不留辅助线，再开启立即恢复', () => {
  const doc = board(start, left, top);
  const free = expectPosition(doc, 74.75, 69.5, 74.75, 69.5, 6, false);
  assert.equal(free.guides.length, 0);
  const snap = Alignment.move(doc, ['moving'], 52.75, 43.5, 6);
  near(snap.dx, 52);
  near(snap.dy, 44);
  expectGuide(snap, 'x');
  expectGuide(snap, 'y');
});

test('多选按外框中心吸附，所有可移动项共用一组平移量，排除锁定项', () => {
  const doc = board(
    node('a', 20, 25, 16, 10),
    node('b', 45, 37, 14, 21),
    node('locked', 240, 190, 10, 10, true),
    node('horizontal', 80, 167, 56, 24),
    node('vertical', 200, 76, 60, 26),
  );
  const before = structuredClone(doc);
  for (const ids of [
    ['a', 'b'],
    ['b', 'a', 'locked'],
  ]) {
    const r = Alignment.move(doc, ids, 68.125, 47.875, 6);
    // Envelope centre (39.5, 41.5) meets the guides at (108, 89).
    near(r.dx, 68.5);
    near(r.dy, 47.5);
    expectGuide(r, 'x');
    expectGuide(r, 'y');
  }
  assert.deepEqual(doc, before);
});

test('锁定对象仍可作为参照，移动与插入的预览均不改写工程或框坐标', () => {
  const doc = board(start, node('locked', 88, 93, 23, 12, true));
  const before = structuredClone(doc);
  expectGuide(expectPosition(doc, 87.75, 53.5, 88, 53.5), 'x');
  const frame = { x: 88.5, y: 61, w: 14, h: 15 };
  const copy = structuredClone(frame);
  const placed = Alignment.insert(doc, frame, 6);
  near(placed.x, 88);
  near(placed.y, 61);
  expectGuide(placed, 'x');
  const free = Alignment.insert(doc, frame, 6, false);
  near(free.x, frame.x);
  near(free.y, frame.y);
  assert.equal(free.guides.length, 0);
  assert.deepEqual(doc, before);
  assert.deepEqual(frame, copy);
});

for (const axis of ['x', 'y']) {
  // Transpose each row into a column to exercise the exact same geometry.
  const box = (id, u, v, w, h) => (axis === 'x' ? node(id, u, v, w, h) : node(id, v, u, h, w));
  const move = (doc, u, v, tu, tv, enabled) =>
    axis === 'x'
      ? expectPosition(doc, u, v, tu, tv, 6, enabled)
      : expectPosition(doc, v, u, tv, tu, 6, enabled);

  test(axis + ' 方向按实际边距居中，形状宽度不同仍保持两个 14 mm 间隔', () => {
    const doc = board(box('moving', 15, 100, 16, 16), box('a', 30, 40, 26, 16), box('b', 100, 40, 14, 16));
    const r = move(doc, 69.3, 40.4, 70, 40);
    expectGuide(r, axis, 'gap');
    expectGuide(r, axis === 'x' ? 'y' : 'x');
    assert.equal(move(doc, 69.3, 40.4, 69.3, 40.4, false).guides.length, 0);
  });

  test(axis + ' 方向可在两端延续 18 mm 间隔，不吸附到其他行列的间距', () => {
    const doc = board(box('moving', 15, 100, 16, 16), box('a', 45, 40, 20, 16), box('b', 83, 40, 22, 16));
    expectGuide(move(doc, 123.45, 40.5, 123, 40), axis, 'gap');
    expectGuide(move(doc, 10.5, 40.5, 11, 40), axis, 'gap');
    const otherRow = move(doc, 123.45, 87, 123.45, 87);
    assert.ok(otherRow.guides.every((g) => g.kind !== 'gap'));
  });
}

test('仅选锁定或非节点对象时无吸附和预览位移', () => {
  const doc = board(node('fixed', 22, 26, 16, 10, true), left, top);
  const r = Alignment.move(doc, ['fixed', 'edge'], 52.75, 43.5, 6);
  assert.equal(r.dx, 0);
  assert.equal(r.dy, 0);
  assert.equal(r.guides.length, 0);
});

test('多个参照都在阈值内时选择最近值，不依赖参照顺序', () => {
  const nearEdge = node('near', 74.8, 181, 36, 15);
  for (const refs of [
    [nearEdge, left],
    [left, nearEdge],
  ]) {
    const r = expectPosition(board(start, ...refs), 74.7, 40, 74.8, 40);
    expectGuide(r, 'x');
  }
});

test('即使框边更接近参照，也不能吸附到越过画板的位置', () => {
  const doc = board(start, node('a', 15.8, 180, 20, 16), node('b', 284.1, 165, 10, 18));
  const atLeft = expectPosition(doc, -0.3, 40, 0, 40);
  const atRight = expectPosition(doc, 284.2, 40, 284, 40);
  expectGuide(atLeft, 'x');
  expectGuide(atRight, 'x');
});
