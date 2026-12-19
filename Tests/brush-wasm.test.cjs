'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { call } = require('./canvas-runtime.cjs');
const { drawing } = require('./canvas-fixture.cjs');

test('应用物理线宽后，画板、候选预览与工程图元保留相同的描边和字重', () => {
  const doc = drawing();
  const width = 1.5 * (25.4 / 72);
  const raw = require('../packages/shapes/common.json').find((row) => row[0] === 'diamond');
  call('ShapeLibrary.sync', { reset: true, add: [JSON.stringify(raw)] });
  for (const [type, id, at] of [
    ['core.vector', 'path', [5, 42]],
    ['core.lib-diamond', 'glyph', [65, 5]],
  ]) {
    const c = call('ShapeLibrary.get', type);
    const n = call('makeNode', c, at, id === 'glyph' ? { title: 'A' } : {}, id, 'b1');
    doc.nodes.push(n);
    doc.order.push(id);
  }
  const left = call('nodeParts', doc.nodes[0]);
  assert.equal(left[0].sw, 0.3);
  assert.equal(left[1].weight, 500);
  for (const node of doc.nodes) {
    node.overrides = {
      fill: '#FFEEDD',
      ink: '#123456',
      accent: '#ABCDEF',
      weight: 700,
      size: 10,
      strokePt: 1.5,
      printScale: 0.5,
    };
  }
  Object.assign(doc.edges[0], { color: '#ABCDEF', strokePt: 1.5, printScale: 0.5 });
  const scene = call('scene', doc);
  const main = call('art.draw', doc, [], 4, false, null).markup;
  const preview = call('art.candidate', doc);
  for (const id of ['left', 'right', 'link', 'path', 'glyph']) {
    const part = scene.parts.find((p) => p.id === id && p.stroke);
    assert.equal(part.sw, width, id);
    assert.equal(part.stroke, '#ABCDEF');
  }
  for (const svg of [main, preview]) {
    assert.match(svg, /font-weight="700"/);
    assert.match(svg, /fill="#FFEEDD"/);
    assert.match(svg, /fill="#123456"/);
    assert.equal(svg.split('stroke-width="' + width + '"').length - 1, 5);
  }
  const selected = call('art.draw', doc, ['link'], 4, false, null).markup;
  assert.match(selected, /stroke-opacity="\.36"/);
  assert.ok(selected.includes('stroke="#ABCDEF" stroke-width="' + width + '"'));
  assert.doesNotMatch(preview, /stroke-opacity="\.36"/);
  call('ShapeLibrary.sync', { reset: true });
});
