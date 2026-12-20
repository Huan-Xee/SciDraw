'use strict';
const { test } = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const { createRequire } = require('node:module');
const { JSDOM } = createRequire(path.join(__dirname, '../apps/desktop/package.json'))('jsdom');
const { call } = require('./canvas-runtime.cjs');
const { drawing, linkedBoard } = require('./canvas-fixture.cjs');
const { createScene } = require('../apps/desktop/src/editor/scene.ts');

function harness(t) {
  const dom = new JSDOM('<svg></svg><svg></svg>');
  t.after(() => dom.window.close());
  const [canvas, expected] = dom.window.document.querySelectorAll('svg');
  const counts = { full: 0, patch: 0 };
  let extent;
  const scene = createScene(
    canvas,
    (...args) => {
      counts.full++;
      return call('art.draw', ...args);
    },
    (...args) => {
      counts.patch++;
      return call('art.selection', ...args);
    },
    (value) => {
      extent = value;
    },
  );
  function paint(doc, ids = [], unit = 4, connect = false, from = null, page = 'b1') {
    scene.render(doc, page, ids, unit, connect, from);
    const full = call('art.draw', doc, ids, unit, connect, from);
    expected.innerHTML = full.markup;
    assert.deepEqual(extent, full.bounds);
    assert.equal(canvas.innerHTML, expected.innerHTML);
  }
  return { canvas, scene, counts, paint };
}

test('切换选区、端口、缩放和连线样式时复用原图元，输出与完整重绘一致', (t) => {
  const doc = drawing();
  doc.order.reverse();
  Object.assign(doc.edges[0], { strokePt: 1.75, color: '#128565' });
  const { canvas, paint, counts } = harness(t);
  paint(doc);
  const rect = canvas.querySelector('g[data-id="left"] rect');
  for (const args of [
    [['left']],
    [['right', 'left']],
    [['left', 'right']],
    [['link']],
    [['link', 'right']],
    [['left'], 8],
    [[], 2, true],
    [[], 2, true, ['left', 'out']],
    [['link'], 2, true],
    [['right'], 2],
    [[], 2],
    [[], 2],
  ]) {
    paint(doc, ...args);
    assert.equal(canvas.querySelector('g[data-id="left"] rect'), rect);
  }
  assert.deepEqual(counts, { full: 1, patch: 11 });
});

test('换页、换稿、修改、撤销、取消预览和重新挂载都必须重绘', (t) => {
  const { canvas, paint, scene, counts } = harness(t);
  const doc = { ...drawing(), documentId: 'a', revision: 1 };
  paint(doc);
  paint(doc, [], 4, false, null, 'b2');
  doc.documentId = 'b';
  paint(doc, [], 4, false, null, 'b2');
  const original = structuredClone(doc);
  doc.nodes[0].frameMm.x += 1;
  doc.revision++;
  paint(doc, [], 4, false, null, 'b2');
  paint(original, [], 4, false, null, 'b2');
  canvas.querySelector('[data-id="left"]').setAttribute('transform', 'translate(5 1)');
  scene.invalidate();
  paint(original, [], 4, false, null, 'b2');
  canvas.replaceChildren();
  paint(original, [], 4, false, null, 'b2');
  assert.deepEqual(counts, { full: 7, patch: 0 });
});

test('300 个节点的画板切换选区，原有 585 个图形和连线全部保留', (t) => {
  const doc = linkedBoard();
  const { canvas, paint, counts } = harness(t);
  paint(doc);
  const children = Array.from(canvas.firstElementChild.children);
  assert.equal(children.length, 586); // shapes, links and one handle group
  paint(doc, ['n7', 'n31']);
  paint(doc, ['n21']);
  children.forEach((node, i) => assert.equal(canvas.firstElementChild.children[i], node));
  assert.deepEqual(counts, { full: 1, patch: 2 });
});

test('跨画板路由代号失效后回退重绘，选线和缩放与整图计算一致', (t) => {
  const doc = linkedBoard();
  const { paint, counts } = harness(t);
  paint(doc);
  paint(doc, ['e3']);
  paint(doc, ['e1'], 8);
  assert.equal(counts.full, 1);
  call('art.draw', drawing(), [], 4, false, null, true);
  paint(doc, ['e3'], 2);
  assert.equal(counts.full, 2);
  const mounted = call('art.draw', doc, [], 4, false, null, true);
  const cached = call(
    'art.selection',
    { routeToken: mounted.routeToken, nodes: [] },
    ['e17'],
    4,
    false,
    null,
    [],
    4,
  );
  const slow = call('art.selection', doc, ['e17'], 4, false, null, [], 4);
  assert.deepEqual(cached, slow);
  assert.equal(cached.edges.length, 1);
});
