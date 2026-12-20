'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');

const source = readFileSync(join(__dirname, 'reference', 'alignment.js'), 'utf8');
const Alignment = process.env.SCIDRAW_RUST_CANVAS ? require('./canvas-runtime.cjs').Alignment : vm.runInNewContext(source + '\nAlignment');
const board = { widthMm: 103, heightMm: 79 };
const doc = (...nodes) => ({ boards: [board], nodes });
const frame = (x, y) => ({ x, y, w: 7, h: 6 });
const node = (id, x, y, locked = false) => ({
  id,
  frameMm: frame(x, y),
  locks: { position: locked },
});
const a = node('a', 11.125, 14.875);
const ref = node('fixed', 34.3, 17.5, true);
// Convert arrays and objects from the isolated canvas context for deep comparison.
const check = (actual, expected) => assert.deepEqual(structuredClone(actual), expected);

test('仅网格按画板原点吸附左上角，缩放和临近参照物不影响落点', () => {
  for (const unit of [2, 6, 16]) {
    const result = Alignment.move(doc(a, ref), ['a'], 23.775, 16.275, unit, false, 5);
    check(result, { dx: 23.875, dy: 15.125, guides: [], gridAxes: ['x', 'y'] });
  }
});

test('两种吸附均关闭时保留原始精度，关闭网格不改变原有接口', () => {
  const d = doc(a, ref);
  const f = frame(34.9002, 31.1504);
  check(Alignment.move(d, ['a'], 23.7752, 16.2754, 6, false, 0), {
    dx: 23.7752,
    dy: 16.2754,
    guides: [],
  });
  check(Alignment.insert(d, f, 6, false), { x: f.x, y: f.y, guides: [] });
  const smart = Alignment.insert(d, f, 6);
  assert.equal(smart.x, 34.3);
  assert.equal(smart.y, 31.15);
  assert.ok(!('gridAxes' in smart));
});

test('智能参照逐轴优先，即使网格更近，辅助线范围也包含吸附后的框', () => {
  const d = doc(a, ref);
  const move = Alignment.move(d, ['a'], 23.775, 16.275, 6, true, 5);
  check([move.dx, move.dy, move.gridAxes], [23.175, 15.125, ['y']]);
  assert.equal(move.guides.length, 1);
  const { axis, at, center, lo, hi } = move.guides[0];
  check([axis, at, center, lo, hi], ['x', 37.8, true, 17.5, 36]);

  const placed = Alignment.insert(d, frame(24.8, 18.3), 6, true, 5);
  check([placed.x, placed.y, placed.gridAxes], [25, 17.5, ['x']]);
  assert.equal(placed.guides[0].axis, 'y');
  const both = Alignment.insert(d, frame(34.9, 18.3), 6, true, 5);
  check([both.x, both.y], [34.3, 17.5]);
  assert.equal(both.guides.length, 2);
  assert.ok(!('gridAxes' in both));
});

test('开启网格仍可等距排列，在另一轴使用网格', () => {
  const d = doc(node('left', 3, 28.5), node('right', 52, 28.5));
  const result = Alignment.insert(d, frame(27.1, 31), 6, true, 5);
  check([result.x, result.y, result.gridAxes], [27.5, 30, ['y']]);
  assert.equal(result.guides[0].kind, 'gap');
  assert.equal(result.guides[0].size, 17.5);
});

test('多选只平移可移动项的整体外框，锁定项和选取顺序不影响坐标', () => {
  const d = doc(a, node('b', 26.8, 9.83), node('locked', 1, 2, true));
  const before = structuredClone(d);
  for (const ids of [
    ['a', 'b'],
    ['b', 'locked', 'a'],
  ]) {
    const result = Alignment.move(d, ids, 5.841, 7.831, 6, false, 2.5);
    check(result, { dx: 6.375, dy: 7.67, guides: [], gridAxes: ['x', 'y'] });
  }
  check(Alignment.move(d, ['locked'], 3, 1, 6, false, 2.5), { dx: 0, dy: 0, guides: [] });
  assert.deepEqual(d, before);
});

test('插入按实际框宽高选画板内最后一条网格线，不修改原框', () => {
  const f = frame(95.9, 72.9);
  check(Alignment.insert(doc(), f, 6, false, 5), { x: 95, y: 70, guides: [], gridAxes: ['x', 'y'] });
  assert.deepEqual(f, frame(95.9, 72.9));
  check(Alignment.insert(doc(), frame(-0.3, -0.2), 6, false, 5), {
    x: 0,
    y: 0,
    guides: [],
    gridAxes: ['x', 'y'],
  });
});

test('整组移到画板边缘时所有成员均在板内，远距离越界仍交由文档拒绝', () => {
  const d = doc(node('a', 10, 10), node('b', 23, 24));
  const edge = Alignment.move(d, ['a', 'b'], 72.9, 48.9, 6, false, 5);
  check(edge, { dx: 70, dy: 45, guides: [], gridAxes: ['x', 'y'] });
  const outside = Alignment.move(d, ['a', 'b'], 90, -30, 6, false, 5);
  check(outside, { dx: 90, dy: -30, guides: [] });
});

test('折点和尺寸控制柄支持小数步长，边界不溢出，禁用时原样返回', () => {
  const xy = [9.9999, 6.7525];
  check(Alignment.point(xy, 0, board), xy);
  check(Alignment.point(xy, 0.5, board), [10, 7]);
  check(Alignment.point([1.15, 0.1 + 0.2], 0.1, board), [1.2, 0.3]);
  check(Alignment.point([102.8, 78.9], 5, board), [100, 75]);
  check(Alignment.point([5.1234, 8.4907], 0.001, board), [5.123, 8.491]);
  assert.deepEqual(xy, [9.9999, 6.7525]);
});
