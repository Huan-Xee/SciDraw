'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const { randomUUID } = require('node:crypto');
const vm = require('node:vm');
const read = (file) => readFileSync(join(__dirname, '..', file), 'utf8');
const ctx = vm.createContext({ DiagramShapes: JSON.parse(read('packages/shapes/diagram.json')), nativeID: randomUUID, nativeCheck: () => '[]', nativeJournal: () => true });
for (const name of ['geometry', 'common-shapes', 'library', 'document']) {
  vm.runInContext(read('Tests/reference/' + name + '.js'), ctx, { filename: name + '.js' });
}
const {
  G,
  ShapeLibrary: library,
  DiagramShapes,
  CommonShapes,
} = vm.runInContext('({G,ShapeLibrary,DiagramShapes,CommonShapes})', ctx);
const call = (action, payload = {}) => JSON.parse(ctx.handleJSON(JSON.stringify({ action, ...payload })));
const success = (res) => assert.equal(res.status, 'ok', res.message);
function reset() {
  success(call('init'));
  success(call('new'));
}
const edit = (...ops) => call('edit', { revision: call('doc').revision, ops });

test('504 个侧栏面板逐项可追溯，不计换色和重复路径仍超过 80%', () => {
  const data = JSON.parse(read('docs/verification/shapes.json'));
  assert.equal(data.total, 13989);
  assert.equal(data.byPanel.length, 504);
  assert.equal(data.idsByIndex.length, data.total);
  const ids = new Set(data.idsByIndex.filter(Boolean));
  assert.equal(ids.size, DiagramShapes.length);
  assert.equal(data.mapped, data.idsByIndex.filter(Boolean).length);
  for (const { first, total, matched } of data.byPanel) {
    assert.equal(data.idsByIndex.slice(first, first + total).filter(Boolean).length, matched);
  }
  const outlines = new Set();
  for (const row of DiagramShapes) {
    assert.ok(ids.has(row[0]));
    outlines.add(JSON.stringify(JSON.parse(row[9]).map((part) => part[0])));
  }
  assert.equal(outlines.size, data.outlines);
  assert.ok(outlines.size / data.total >= 0.8);
  assert.ok(CommonShapes.length >= 200);
});
test('全库缩略图和图元仅使用纯色、有限尺寸、受限绝对路径和唯一标识', () => {
  const ids = new Set();
  for (const item of library.items) {
    const t = item.type;
    assert.ok(!ids.has(t));
    ids.add(t);
    assert.equal(library.get(t), item);
    assert.match(t, /^core\.lib-[a-z0-9_-]{1,64}$/);
    assert.ok(
      item.label.length <= 200 &&
        item.label.trim() &&
        item.sizeMm.every((n) => Number.isFinite(n) && n >= 0.05 && n < 156),
    );
    const thumb = library.thumb(t);
    assert.ok(
      thumb.startsWith('<svg') &&
        thumb.includes('<path') &&
        !/script|image|href|NaN|undefined|Infinity/.test(thumb),
      t,
    );
    const node = G.makeNode(item, [5, 7], {}, 'test', 'b1');
    const parts = G.nodeParts(node);
    assert.ok(parts.length > 0);
    for (const p of parts) {
      assert.equal(p.kind, 'path');
      assert.match(p.d, /^M[MLCQZ .\d-]+$/);
      assert.ok(p.sw >= 0 && p.sw <= 2);
      for (const col of [p.stroke, p.fill]) assert.match(col, /^(?:none|#[\da-fA-F]{6})$/);
    }
  }
});
test('插入、改名、改色、缩放、连接、存取和撤销不复制图形库数据', () => {
  reset();
  const resistor = library.items.find((c) => c.group === '电气与电子' && c.label === 'Resistor');
  success(
    edit(
      { op: 'node.create', type: 'core.lib-diamond', atMm: [8, 15] },
      { op: 'node.create', type: resistor.type, atMm: [60, 20] },
    ),
  );
  const [a, b] = call('doc').nodes;
  const before = call('scene');
  success(
    edit(
      { op: 'node.setText', id: a.id, text: '判断' },
      { op: 'node.resize', id: a.id, patch: { w: 30, h: 18 } },
      { op: 'style.patch', id: b.id, patch: { accent: '#AB3344' } },
      { op: 'edge.connect', from: [a.id, 'out'], to: [b.id, 'in'] },
    ),
  );
  const doc = call('doc'),
    after = call('scene');
  assert.equal(doc.edges.length, 1);
  assert.ok(after.parts.some((p) => p.text === '判断'));
  assert.ok(after.parts.some((p) => p.stroke === '#AB3344' || p.fill === '#AB3344'));
  assert.ok(!doc.nodes.some((n) => n.snapshot || n.definition));
  assert.equal(call('state').catalog.length, 8);
  success(call('undo'));
  assert.deepEqual(call('scene'), before);
  success(call('open', { doc }));
  assert.deepEqual(call('scene'), after);
  const bad = structuredClone(doc);
  bad.nodes[0].type = 'core.lib-missing-asset';
  assert.equal(call('open', { doc: bad }).status, 'rejected');
  assert.deepEqual(call('scene'), after);
});
test('跨进程组件查询支持中文和技术名；单次响应保留长度限制', () => {
  reset();
  const remote = (query) => call('remote', { client: 'tester', tool: 'catalog', args: { query } });
  success(call('bridge', { enabled: true }));
  remote('菱形');
  success(call('allow', { client: 'tester', mode: 'read' }));
  assert.ok(remote('菱形').items.some((c) => c.type === 'core.lib-diamond'));
  assert.ok(remote('Resistor').items.some((c) => c.label === 'Resistor'));
  assert.equal(remote('AWS').items.length, 40);
});
