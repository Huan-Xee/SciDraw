'use strict';
// Run with node --test Tests/document.test.cjs. This harness executes the same
// JS source as the macOS host. It intentionally does not test sockets or ZIP.
const test = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const { createHash, randomUUID } = require('node:crypto');
const vm = require('node:vm');
const root = join(__dirname, '..');
const read = (path) => readFileSync(join(root, path), 'utf8');
const example = (name) => JSON.parse(read('resources/examples/' + name));
const parse = (name) => JSON.parse(read('resources/examples/geology/' + name));
const hash = (text) => createHash('sha256').update(text).digest('hex');

function success(result, status = 'ok') {
  assert.equal(result.status, status, JSON.stringify(result));
  return result;
}
function rejected(result, code) {
  assert.equal(result.status, 'rejected', JSON.stringify(result));
  assert.equal(result.committed, false);
  assert.equal(result.code, code, JSON.stringify(result));
  return result;
}

function createHost(packs = []) {
  const writes = [],
    checks = [];
  let diskFull = false,
    clock = 1_700_000_000_000;
  const runtime = vm.createContext({
    Date: class extends Date {
      static now() {
        return clock;
      }
    },
    nativeID: randomUUID,
    nativeCheck: (input) => {
      checks.push(JSON.parse(input));
      return '[]';
    },
    nativeJournal: (input) => {
      if (diskFull) return false;
      writes.push(JSON.parse(input));
      return true;
    },
  });
  // These contract tests use the original core and installed packs. The
  // complete bundled shape dataset is exercised in library.test.cjs.
  vm.runInContext('const DiagramShapes = [];', runtime);
  for (const filename of ['Web/geometry.js', 'Web/common-shapes.js', 'Web/library.js', 'Web/document.js']) {
    vm.runInContext(read(filename), runtime, { filename });
  }
  const call = (action, payload = {}) =>
    JSON.parse(runtime.handleJSON(JSON.stringify({ action, ...payload })));
  const doc = () => call('doc');
  const state = () => call('state');
  const edit = (...ops) => call('edit', { revision: doc().revision, ops });
  const remote = (tool, args = {}, client = 'CLI-1') => call('remote', { client, tool, args });
  const pair = (mode = 'apply', client = 'CLI-1') => {
    if (!state().enabled) success(call('bridge', { enabled: true }));
    rejected(remote('context', {}, client), 'PAIRING_REQUIRED');
    success(call('allow', { client, mode }));
    return success(remote('context', {}, client));
  };
  // Chapter 10 stores snapshots separately. The host expands the reference
  // before opening. Run the production recipe for this one synthetic fixture.
  const attachSnapshot = vm.runInContext(
    `(body, packs) => {
    const doc=JSON.parse(body), list=G.catalog(JSON.parse(packs));
    for (const n of doc.nodes) G.refresh(n,list.find(c=>c.type===n.type));
    return JSON.stringify(doc);
  }`,
    runtime,
  );
  success(call('init', { packs }));
  return {
    call,
    doc,
    state,
    edit,
    pair,
    remote,
    writes,
    checks,
    scene: () => call('scene'),
    attach: (doc) => JSON.parse(attachSnapshot(JSON.stringify(doc), JSON.stringify(packs))),
    simulateDiskFull: (enabled) => {
      diskFull = enabled;
    },
    advance: (ms) => {
      clock += ms;
    },
  };
}

test('legacy documents keep their content and adopt the current file marker', () => {
  const h = createHost();
  const original = { ...h.doc(), title: 'sfig · 采样数据' };
  assert.equal(original.format, 'scidraw');
  success(h.call('open', { doc: { ...original, format: 'sfig' } }));
  assert.deepEqual(h.doc(), original);
  for (const bad of [{ format: 'unrecognized' }, { format: 'sfig', schemaVersion: 2 }]) {
    assert.equal(h.call('open', { doc: { ...original, ...bad } }).status, 'rejected');
    assert.deepEqual(h.doc(), original);
  }
});

function request(context, ops, requestId = randomUUID()) {
  const { documentId, revision, scope } = context;
  return {
    apiVersion: 1,
    requestId,
    documentId,
    baseRevision: revision,
    scope,
    mode: 'apply',
    ops,
    checks: ['geometry', 'ports', 'bounds', 'fonts'],
  };
}
const params = (id, patch) => ({ op: 'node.setParams', id, patch });
const move = (id, atMm) => ({ op: 'node.move', id, atMm });
const bend = (id, points) => ({ op: 'edge.setWaypoints', id, points });
const selectedStrip = (h) => h.doc().nodes.find((n) => n.type === 'core.strip');

function geology() {
  const pack = parse('manifest.json');
  const paths = ['manifest.json', 'LICENSE.txt', ...pack.contributes.map((c) => c.src)];
  const bytes = (path) => read('resources/examples/geology/' + path);
  pack.digest = hash(
    paths
      .sort()
      .map((path) => hash(bytes(path)) + '  ' + path + '\n')
      .join(''),
  );
  assert.equal(pack.digest, 'b8594ffbbc1487f43571c8757ef88bc5c5f82547a714f792f22e4ebf9e438352');
  pack.key = pack.id + '@' + pack.version;
  for (const c of pack.contributes) {
    if (c.kind !== 'illustration') c.definition = parse(c.src);
    else {
      // Fixed fixture from §16.2. Native StorageTests cover actual SVG parsing.
      c.definition = {
        parts: [
          { kind: 'rect', x: 0.25, y: 0.25, w: 17.5, h: 23.5, fill: '#F3F4F4', stroke: '#27323B', sw: 0.3 },
          { kind: 'path', d: 'M0.4 7 L6 9 L12 6 L17.6 8 L17.6 15 L10 17 L0.4 14 Z', fill: '#B9CCD6' },
          {
            kind: 'path',
            d: 'M0.4 7 L6 9 L12 6 L17.6 8 M0.4 14 L10 17 L17.6 15',
            fill: 'none',
            stroke: '#27323B',
            sw: 0.25,
          },
          {
            kind: 'path',
            d: 'M2 3 H6 M9 4 H14 M3 19 H8 M11 21 H16',
            fill: 'none',
            stroke: '#687782',
            sw: 0.3,
          },
        ],
      };
    }
  }
  return pack;
}

test('§7.3 + §10.1 · 原始修订、选区和对象 ID，提交后报告 15 浅 10 深', () => {
  const h = createHost([geology()]);
  const doc = h.attach(example('document.json'));
  const change = example('change.json');
  success(h.call('new'));
  success(h.call('open', { doc }));
  for (const ids of [['n12'], [], ['n12'], [], ['n12']]) success(h.call('select', { ids }));
  const context = h.pair();
  assert.equal(context.selectionVersion, change.scope.selectionVersion);
  assert.equal(context.selection[0].id, 'n12');
  const result = success(h.remote('change', change), 'committed');
  assert.equal(result.revision, 42);
  assert.equal(result.transactionId, 'tx-42');
  assert.equal(result.undoable, true);
  assert.deepEqual(result.diff, { created: [], updated: ['n12'], deleted: [], rerouted: [] });
  assert.deepEqual(result.values.n12, { count: 25, highlight: 10, normal: 15 });
  assert.deepEqual(result.checks, { errors: [], warnings: [] });
  assert.deepEqual(h.doc().nodes[0].frameMm, doc.nodes[0].frameMm);
  assert.deepEqual(h.doc().nodes[0].snapshot.ports, doc.nodes[0].snapshot.ports);
  const stale = rejected(h.remote('change', { ...change, requestId: 'req-041-b' }), 'REVISION_CONFLICT');
  assert.equal(stale.currentRevision, 42);
  assert.deepEqual(stale.changedIds, ['n12']);
  assert.equal(stale.nextTool, 'scidraw_changes');
  assert.equal(h.writes.length, 1);
});

test('§7.6 · 双分支预览、审批、临时 ID、端口、同列布局及局部改名', () => {
  const h = createHost();
  const draft = example('branch-preview.json');
  success(h.call('new'));
  const baseline = h.doc();
  baseline.documentId = draft.documentId;
  baseline.boards[0].id = draft.scope.boardId;
  success(h.call('open', { doc: baseline }));
  h.pair();
  const proposal = h.remote('change', draft);
  assert.ok(['pending', 'previewed'].includes(proposal.status), JSON.stringify(proposal));
  assert.deepEqual(h.doc(), baseline);
  assert.equal(h.writes.length, 0);
  assert.equal(h.state().proposals.length, 1);
  const requestId = draft.requestId;
  const result = success(h.call('decide', { requestId, client: 'CLI-1', accept: true }), 'committed');
  const { idMap } = result;
  assert.deepEqual(idMap, proposal.idMap);
  assert.deepEqual(h.remote('result', { requestId }), result);
  const committed = h.doc();
  assert.equal(committed.revision, 1);
  assert.equal(committed.nodes.length, 5);
  assert.equal(committed.edges.length, 5);
  const node = (key) => committed.nodes.find((n) => n.id === idMap[key]);
  assert.equal(node('$temporal').frameMm.x, node('$stats').frameMm.x);
  assert.notEqual(node('$temporal').frameMm.y, node('$stats').frameMm.y);
  assert.equal(committed.edges.filter((e) => e.from[0] === idMap.$source).length, 2);
  assert.deepEqual(
    committed.edges
      .filter((e) => e.to[0] === idMap.$merge)
      .map((e) => e.to[1])
      .sort(),
    ['in1', 'in2'],
  );
  const context = success(h.remote('context'));
  const rename = request(context, [{ op: 'node.setText', id: idMap.$stats, text: '频域特征' }]);
  success(h.remote('change', rename), 'committed');
  const next = h.doc();
  assert.equal(next.nodes.find((n) => n.id === idMap.$stats).params.title, '频域特征');
  assert.deepEqual(
    next.nodes.map((n) => n.frameMm),
    committed.nodes.map((n) => n.frameMm),
  );
  assert.deepEqual(next.edges, committed.edges);
});

test('T03 · 总数、高亮、括线、派生标签、分母与撤销步数', () => {
  const h = createHost();
  const id = selectedStrip(h).id,
    initial = h.doc(),
    scene = h.scene();
  const parts = () => h.scene().parts.filter((p) => p.id === id);
  const cells = () => parts().filter((p) => p.kind === 'rect');
  const labels = () =>
    parts()
      .filter((p) => p.kind === 'text')
      .map((p) => p.text);
  const bracket = () => parts().find((p) => p.kind === 'path').d;
  const from = bracket();
  assert.equal(
    cells().findIndex((p) => p.fill === '#215B9C'),
    13,
  );
  success(h.edit(params(id, { highlight: 10 })));
  assert.equal(cells().length, 25);
  assert.equal(cells().filter((p) => p.fill === '#CEDBE8').length, 15);
  assert.equal(cells().filter((p) => p.fill === '#215B9C').length, 10);
  assert.notEqual(bracket(), from);
  assert.ok(labels().includes('最近 10 项'));
  assert.ok(labels().includes('较早 15 项'));
  assert.ok(labels().includes('目标段长  N = 25'));
  assert.equal((labels().join('').replaceAll(' ', '').match(/\/25/g) || []).length, 2);
  const after = h.doc();
  assert.match(rejected(h.edit(params(id, { count: 8 })), 'PARAM_RANGE').message, /共享数不能大于总数/);
  assert.deepEqual(h.doc(), after);
  assert.equal(h.writes.length, 1);
  success(h.call('undo'));
  assert.deepEqual(h.doc(), { ...initial, revision: 2 });
  assert.deepEqual(h.scene(), scene);
  assert.equal(h.state().undo, false);
  success(h.call('redo'));
  assert.deepEqual(h.doc(), { ...after, revision: 3 });
});

test('T04 · GUI、CLI、MCP 三种来源给同一服务的编辑结果及几何一致', () => {
  const baseline = createHost().doc();
  const id = baseline.nodes.find((n) => n.type === 'core.strip').id;
  const ops = [params(id, { highlight: 10 }), { op: 'layout.reflow', targetIds: [id], preserveManual: true }];
  const outcomes = ['GUI', 'CLI-1', 'MCP-1'].map((client) => {
    const h = createHost();
    success(h.call('open', { doc: baseline }));
    success(h.call('select', { ids: [id] }));
    const context = h.pair('apply', client);
    if (client === 'GUI') success(h.edit(...ops));
    else success(h.remote('change', request(context, ops), client), 'committed');
    const { checks } = success(h.remote('check', {}, client));
    assert.ok(h.checks.at(-1).parts.every((p) => p.id === id));
    const answer = { doc: h.doc(), scene: h.scene(), checks };
    success(h.call('undo'));
    assert.deepEqual(h.doc(), { ...baseline, revision: 2 });
    return answer;
  });
  assert.deepEqual(outcomes[0], outcomes[1]);
  assert.deepEqual(outcomes[1], outcomes[2]);
});

test('T06 · 同一请求重复三次仅提交一次，回执可查询，异内容复用被拒绝', () => {
  const h = createHost(),
    context = h.pair(),
    id = context.selection[0].id;
  const req = request(context, [params(id, { highlight: 10 })]);
  const result = success(h.remote('change', req), 'committed');
  for (let i = 0; i < 2; i++) assert.deepEqual(h.remote('change', req), result);
  const reordered = Object.fromEntries(Object.entries(req).reverse());
  reordered.scope = Object.fromEntries(Object.entries(req.scope).reverse());
  assert.deepEqual(h.remote('change', reordered), result);
  assert.deepEqual(h.remote('result', { requestId: req.requestId }), result);
  rejected(h.remote('change', { ...req, ops: [params(id, { highlight: 9 })] }), 'REQUEST_ID_REUSED');
  assert.equal(h.doc().revision, 1);
  assert.equal(h.writes.length, 1);
  assert.equal(h.state().events.length, 1);
  assert.equal(success(h.remote('changes', { since: 0 })).changes.length, 1);
  success(
    h.remote('undo', {
      documentId: context.documentId,
      baseRevision: 1,
      selectionVersion: context.selectionVersion,
      transactionId: result.transactionId,
    }),
    'committed',
  );
  assert.equal(selectedStrip(h).params.highlight, 12);
});

test('T07 · 人工移动折点使旧修订失效，拖拽、切换选区、撤权均阻断写入', () => {
  const h = createHost(),
    context = h.pair(),
    id = context.selection[0].id;
  const op = params(id, { highlight: 10 });
  const old = request(context, [op]);
  const edge = h.doc().edges[0];
  success(h.edit(bend(edge.id, [[37, 38]])));
  const after = h.doc();
  const conflict = rejected(h.remote('change', old), 'REVISION_CONFLICT');
  assert.equal(conflict.currentRevision, 1);
  assert.deepEqual(conflict.changedIds, []); // The line is outside the read grant.
  assert.deepEqual(h.doc(), after);
  const fresh = success(h.remote('context'));
  success(h.call('busy', { id }));
  rejected(h.remote('change', request(fresh, [op])), 'OBJECT_BUSY');
  success(h.call('busy', { id: null }));
  success(h.call('select', { ids: [edge.id] }));
  rejected(h.remote('change', request(fresh, [op])), 'SELECTION_CHANGED');
  rejected(h.remote('context'), 'SELECTION_CHANGED');
  success(h.call('deny', { client: 'CLI-1' }));
  rejected(h.remote('change', request(fresh, [op])), 'PAIRING_REQUIRED');
  success(h.call('bridge', { enabled: false }));
  rejected(h.remote('result', { requestId: old.requestId }), 'SCOPE_DENIED');
  assert.deepEqual(h.doc(), after);
});

test('T07 · 待确认结果不能覆盖之后的人工编辑', () => {
  const h = createHost(),
    ctx = h.pair('preview'),
    id = ctx.selection[0].id;
  const req = request(ctx, [params(id, { highlight: 10 })]);
  success(h.remote('change', req), 'pending');
  success(h.edit(params(id, { highlight: 9 })));
  rejected(h.remote('result', { requestId: req.requestId }), 'STALE_PREVIEW');
  rejected(
    h.call('decide', { client: 'CLI-1', requestId: req.requestId, accept: true }),
    'REVISION_CONFLICT',
  );
  assert.equal(selectedStrip(h).params.highlight, 9);
  assert.equal(h.writes.length, 1);
  success(h.remote('cancel', { requestId: req.requestId }), 'cancelled');
});

test('T17 · 200 项批处理中第 180 项无效，全批不改文档、不写日志、不占历史', () => {
  const h = createHost(),
    ctx = h.pair(),
    id = ctx.selection[0].id;
  const initial = h.doc();
  const ops = Array.from({ length: 200 }, (_, i) => params(id, { highlight: i === 179 ? 26 : i % 25 }));
  const fail = rejected(h.remote('change', request(ctx, ops)), 'PARAM_RANGE');
  assert.equal(fail.opIndex, 179);
  assert.deepEqual(h.doc(), initial);
  assert.equal(h.writes.length, 0);
  assert.equal(h.state().undo, false);
  ops[179].patch.highlight = 5;
  success(h.remote('change', request(ctx, ops)), 'committed');
  assert.equal(h.doc().revision, 1);
  assert.equal(h.writes.length, 1);
  success(h.call('undo'));
  assert.deepEqual(h.doc(), { ...initial, revision: 2 });
});

test('T17 · 两个已授权客户端从同一修订重排，只接受先完成的事务', () => {
  const h = createHost(),
    cli = h.pair(),
    mcp = h.pair('apply', 'MCP-1');
  const id = cli.selection[0].id;
  const batch = (ctx, highlight) =>
    request(ctx, [params(id, { highlight }), { op: 'layout.reflow', targetIds: [id], preserveManual: true }]);
  const first = batch(cli, 10),
    second = batch(mcp, 11);
  assert.equal(first.baseRevision, second.baseRevision);
  success(h.remote('change', first), 'committed');
  const stale = rejected(h.remote('change', second, 'MCP-1'), 'REVISION_CONFLICT');
  assert.deepEqual(stale.changedIds, [id]);
  rejected(h.remote('result', { requestId: first.requestId }, 'MCP-1'), 'NOT_FOUND');
  assert.equal(selectedStrip(h).params.highlight, 10);
  assert.equal(h.writes.length, 1);
});

test('T07 · 断开前的方案不能进入另一个文档，旧会话无法自动获得新权限', () => {
  const h = createHost(),
    ctx = h.pair('preview');
  const edit = request(ctx, [params(ctx.selection[0].id, { highlight: 10 })]);
  success(h.remote('change', edit), 'pending');
  success(h.call('new'));
  assert.notEqual(h.doc().documentId, ctx.documentId);
  assert.deepEqual(h.state().access, []);
  assert.deepEqual(h.state().proposals, []);
  rejected(h.call('decide', { client: 'CLI-1', requestId: edit.requestId, accept: true }), 'NOT_FOUND');
  rejected(h.remote('change', edit), 'PAIRING_REQUIRED');
  assert.deepEqual(h.doc().nodes, []);
  assert.equal(h.writes.length, 0);
});

test('固定障碍绕行、手工折点保留及无解时回滚', () => {
  const h = createHost(),
    doc = h.doc(),
    edge = doc.edges[0],
    strip = selectedStrip(h);
  const block = doc.nodes.find((n) => n.type === 'core.shape');
  block.frameMm = { x: 35, y: 43, w: 5, h: 8 };
  block.locks.position = true;
  success(h.call('open', { doc }));
  const route = () => h.scene().parts.find((p) => p.id === edge.id).d;
  const segments = route()
    .slice(2)
    .split(' L ')
    .map((q) => q.split(' ').map(Number));
  assert.ok(segments.length >= 4);
  for (let i = 1; i < segments.length; i++) {
    const [x, y] = segments[i - 1],
      [u, v] = segments[i];
    assert.ok(x === u || y === v);
    assert.ok(Math.max(x, u) <= 35 || Math.min(x, u) >= 40 || Math.max(y, v) <= 43 || Math.min(y, v) >= 51);
  }
  rejected(h.edit(move(block.id, [40, 40])), 'OBJECT_LOCKED');
  success(h.edit(bend(edge.id, [[37, 40]])));
  const path = route();
  success(
    h.edit(params(strip.id, { highlight: 10 }), {
      op: 'layout.reflow',
      targetIds: [strip.id],
      preserveManual: true,
    }),
  );
  assert.equal(route(), path);
  assert.deepEqual(h.doc().edges[0].points, [[37, 40]]);
  const valid = h.doc();
  rejected(h.edit(bend(edge.id, [[37, 46]])), 'LAYOUT_BLOCKED');
  assert.deepEqual(h.doc(), valid);
  const blocked = structuredClone(valid);
  blocked.nodes.find((n) => n.id === block.id).frameMm = { x: 35, y: 0, w: 5, h: 96 };
  rejected(h.call('open', { doc: blocked }), 'LAYOUT_BLOCKED');
  assert.deepEqual(h.doc(), valid);
  assert.equal(h.writes.length, 2);
});

test('固定连接端口、研究参数锁与日志写入故障均保留现有图稿', () => {
  const h = createHost(),
    doc = h.doc(),
    strip = selectedStrip(h);
  doc.edges[0].locked = true;
  doc.nodes.find((n) => n.id === strip.id).locks.params = true;
  success(h.call('open', { doc }));
  rejected(h.edit(move(strip.id, [48, 42])), 'OBJECT_LOCKED');
  rejected(h.edit(params(strip.id, { highlight: 10 })), 'OBJECT_LOCKED');
  h.simulateDiskFull(true);
  rejected(h.edit({ op: 'document.rename', title: '未写入' }), 'FILE_ERROR');
  assert.deepEqual(h.doc(), doc);
  assert.equal(h.writes.length, 0);
  assert.equal(h.state().undo, false);
});

test('§16 · 地学模板端口、采样边界及缺包快照重装', () => {
  const pack = geology(),
    h = createHost([pack]);
  success(h.call('new', { width: 156, height: 48 }));
  success(h.edit({ op: 'template.insert', type: pack.key + '/sampling' }));
  const doc = h.doc(),
    strip = doc.nodes.find((n) => n.type.endsWith('/sample-strip'));
  assert.equal(doc.nodes.length, 2);
  assert.equal(doc.edges.length, 1);
  assert.equal(h.scene().parts[0].d, 'M 34 24 L 56 24');
  const cells = () => h.scene().parts.filter((p) => p.id === strip.id);
  assert.equal(cells().length, 25);
  assert.equal(cells()[0].w, 2.7);
  assert.equal(cells()[1].x - cells()[0].x, 3);
  assert.equal(
    cells().findIndex((p) => p.fill === '#215B9C'),
    13,
  );
  success(h.edit(params(strip.id, { highlight: 10 })));
  assert.equal(
    cells().findIndex((p) => p.fill === '#215B9C'),
    15,
  );
  for (const highlight of [0, 25]) {
    success(h.edit(params(strip.id, { highlight })));
    assert.equal(cells().filter((p) => p.fill === '#215B9C').length, highlight);
  }
  rejected(h.edit(params(strip.id, { highlight: 26 })), 'PARAM_RANGE');
  success(h.call('undo'));
  assert.equal(cells().filter((p) => p.fill === '#215B9C').length, 0);
  const saved = h.doc(),
    scene = h.scene(),
    fresh = createHost();
  success(fresh.call('open', { doc: saved }));
  assert.deepEqual(fresh.scene(), scene);
  rejected(fresh.edit(params(strip.id, { highlight: 12 })), 'PLUGIN_MISSING');
  success(fresh.edit({ op: 'node.create', type: 'core.text', atMm: [5, 1] }));
  success(fresh.call('plugins', { packs: [{ ...pack, digest: '0'.repeat(64) }] }));
  rejected(fresh.edit(params(strip.id, { highlight: 12 })), 'PLUGIN_MISSING');
  success(fresh.call('plugins', { packs: [pack] }));
  success(fresh.edit(params(strip.id, { highlight: 12 })));
  assert.equal(fresh.doc().nodes.find((n) => n.id === strip.id).params.highlight, 12);
});

test('未知字段、失效引用、只读或超范围请求均不会修改图稿', () => {
  const h = createHost(),
    before = h.doc();
  const invalid = structuredClone(before);
  invalid.edges[0].to[0] = 'missing';
  rejected(h.call('open', { doc: invalid }), 'INVALID_PORT');
  rejected(h.call('open', { doc: { ...before, secret: true } }), 'INVALID_INPUT');
  const read = h.pair('read', 'MCP-1'),
    op = params(read.selection[0].id, { highlight: 10 });
  rejected(h.remote('change', request(read, [op]), 'MCP-1'), 'SCOPE_DENIED');
  const ctx = h.pair();
  const other = before.nodes.find((n) => n.type === 'core.matrix').id;
  rejected(h.remote('read', { ids: [other] }), 'SCOPE_DENIED');
  rejected(h.remote('change', request(ctx, [params(other, { layers: 2 })])), 'SCOPE_DENIED');
  rejected(h.remote('change', { ...request(ctx, [op]), documentId: 'another-doc' }), 'SCOPE_DENIED');
  rejected(h.remote('change', request(ctx, [{ ...op, extra: 1 }])), 'INVALID_INPUT');
  assert.deepEqual(h.doc(), before);
  assert.equal(h.writes.length, 0);
});

test('T07 · 五分钟未批准即终止预览，读查询不延长三十分钟授权', () => {
  const h = createHost(),
    ctx = h.pair('preview'),
    id = ctx.selection[0].id;
  rejected(h.remote('change', request(ctx, [params(id, { highlight: 12 })])), 'NO_CHANGE');
  assert.deepEqual(h.state().proposals, []);
  const change = request(ctx, [params(id, { highlight: 10 })]);
  const token = { requestId: change.requestId };
  success(h.remote('change', change), 'pending');
  h.advance(299999);
  success(h.remote('result', token), 'pending');
  h.advance(1);
  const expired = rejected(h.remote('result', token), 'STALE_PREVIEW');
  assert.deepEqual(h.remote('change', change), expired);
  assert.deepEqual(h.state().proposals, []);
  rejected(h.call('decide', { ...token, client: 'CLI-1', accept: true }), 'NOT_FOUND');
  assert.equal(h.writes.length, 0);
  h.advance(1499999);
  success(h.remote('context'));
  h.advance(1);
  rejected(h.remote('context'), 'PAIRING_REQUIRED');
  assert.deepEqual(h.state().access, []);
});

test('T07 · 撤权和资源变化立即作废待批提案，同名客户端重配不继承', () => {
  const h = createHost(),
    ctx = h.pair('preview'),
    id = ctx.selection[0].id;
  const change = request(ctx, [params(id, { highlight: 10 })]);
  const token = { requestId: change.requestId };
  success(h.remote('change', change), 'pending');
  success(h.call('deny', { client: 'CLI-1' }));
  h.pair('preview');
  rejected(h.remote('result', token), 'NOT_FOUND');
  rejected(h.call('decide', { ...token, client: 'CLI-1', accept: true }), 'NOT_FOUND');
  success(h.remote('change', change), 'pending');
  success(h.call('plugins', { packs: [geology()] }));
  rejected(h.remote('result', token), 'STALE_PREVIEW');
  assert.deepEqual(h.state().proposals, []);
  assert.equal(h.writes.length, 0);
});

test('T15 · 受限修改不能通过移动障碍重排无关连线，也不泄露连线 ID', () => {
  const h = createHost(),
    doc = h.doc();
  const shape = doc.nodes.find((n) => n.type === 'core.shape');
  Object.assign(shape.frameMm, { w: 5, h: 5 });
  success(h.call('open', { doc }));
  success(h.call('select', { ids: [shape.id] }));
  const grant = h.pair();
  const path = h.scene().parts[0].d;
  rejected(h.remote('change', request(grant, [move(shape.id, [35, 46])])), 'SCOPE_DENIED');
  const blocked = rejected(h.remote('change', request(grant, [move(shape.id, [28, 46])])), 'LAYOUT_BLOCKED');
  assert.equal(blocked.objectId, undefined);
  assert.ok(!JSON.stringify(blocked).includes(doc.edges[0].id));
  assert.equal(h.scene().parts[0].d, path);
  assert.deepEqual(h.doc(), doc);
  assert.equal(h.writes.length, 0);
  // With an actual incident node in scope, endpoint changes remain legal.
  success(h.call('deny', { client: 'CLI-1' }));
  const matrix = doc.nodes.find((n) => n.type === 'core.matrix');
  success(h.call('select', { ids: [matrix.id] }));
  const allowed = h.pair();
  success(h.remote('change', request(allowed, [move(matrix.id, [14, 38])])), 'committed');
  assert.notEqual(h.scene().parts[0].d, path);
});

test('T15 · 已有连线需显式授权，不能混用节点 ID 或只许新建的策略', () => {
  const h = createHost(),
    edge = h.doc().edges[0];
  success(h.call('select', { ids: [edge.id] }));
  const ctx = h.pair(),
    op = bend(edge.id, [[38, 42]]);
  const wrongKind = request(ctx, [op]);
  wrongKind.scope = { ...ctx.scope, nodeIds: [edge.id], edgeIds: [] };
  rejected(h.remote('change', wrongKind), 'SCOPE_DENIED');
  const newOnly = request(ctx, [op]);
  newOnly.scope = { ...ctx.scope, edgePolicy: 'created-only' };
  rejected(h.remote('change', newOnly), 'SCOPE_DENIED');
  success(h.remote('change', request(ctx, [op])), 'committed');
  assert.deepEqual(h.doc().edges[0].points, op.points);
});

test('T15 · 撤销绑定提交时的授权实例，同一进程重配后不可反转上一次授权的事务', () => {
  const h = createHost(),
    ctx = h.pair(),
    id = ctx.selection[0].id;
  const result = success(h.remote('change', request(ctx, [params(id, { highlight: 10 })])), 'committed');
  const updated = h.doc();
  success(h.call('deny', { client: 'CLI-1' }));
  const other = updated.nodes.find((n) => n.type === 'core.matrix');
  success(h.call('select', { ids: [other.id] }));
  const second = h.pair();
  rejected(
    h.remote('undo', {
      documentId: second.documentId,
      baseRevision: second.revision,
      selectionVersion: second.selectionVersion,
      transactionId: result.transactionId,
    }),
    'SCOPE_DENIED',
  );
  assert.deepEqual(h.doc(), updated);
  success(h.call('undo'));
  assert.equal(selectedStrip(h).params.highlight, 12);
});

test('T06 · 活动审批不被后续 500 份回执挤出，批准只写一次', () => {
  const h = createHost(),
    ctx = h.pair('preview'),
    id = ctx.selection[0].id;
  const change = request(ctx, [params(id, { highlight: 10 })]);
  success(h.remote('change', change), 'pending');
  for (let i = 0; i < 501; i++) {
    const bad = { ...change, requestId: 'batch-' + i, baseRevision: 99 };
    rejected(h.remote('change', bad), 'REVISION_CONFLICT');
  }
  success(h.remote('result', { requestId: change.requestId }), 'pending');
  const accept = { client: 'CLI-1', requestId: change.requestId, accept: true };
  success(h.call('decide', accept), 'committed');
  rejected(h.call('decide', accept), 'NOT_FOUND');
  assert.equal(h.writes.length, 1);
});

test('§7 · 文档服务复核桥接参数，缺少字段、类型错配及不可满足的同列约束全批回滚', () => {
  const h = createHost(),
    ctx = h.pair(),
    id = ctx.selection[0].id;
  const change = request(ctx, [params(id, { highlight: 10 })]);
  for (const [tool, args] of [
    ['read', { ids: null }],
    ['check', { profile: 1 }],
    ['catalog', { query: 1 }],
    ['context', { extra: true }],
    ['changes', { since: -1 }],
    ['undo', { baseRevision: 0, transactionId: 'tx-1' }],
    ['result', {}],
    ['cancel', {}],
  ]) {
    rejected(h.remote(tool, args), 'INVALID_INPUT');
  }
  for (const fields of [{ edgeIds: false }, { allowCreate: 1 }, { edgeIds: [null] }]) {
    const malformed = { ...change, requestId: randomUUID(), scope: { ...change.scope, ...fields } };
    rejected(h.remote('change', malformed), 'INVALID_INPUT');
  }
  assert.equal(h.writes.length, 0);
  const draft = example('branch-preview.json');
  success(h.call('new'));
  const blank = h.pair();
  draft.documentId = blank.documentId;
  draft.scope.boardId = blank.board.id;
  draft.scope.selectionVersion = blank.selectionVersion + 1;
  rejected(h.remote('change', draft), 'SELECTION_CHANGED');
  draft.requestId = randomUUID();
  draft.scope.selectionVersion = blank.selectionVersion;
  draft.ops.at(-1).sameColumn = [['$source', '$target']];
  rejected(h.remote('change', draft), 'LAYOUT_BLOCKED');
  assert.equal(h.writes.length, 0);
});

test('§10 · 快照端口、来源和参数在无插件环境也受校验，非法工程不替换当前文档', () => {
  const fixture = createHost([geology()]).attach(example('document.json'));
  const h = createHost(),
    before = h.doc();
  for (const mutate of [
    (n) => {
      n.params.highlight = 26;
    },
    (n) => {
      n.snapshot.ports.push(n.snapshot.ports[0]);
    },
    (n) => {
      n.snapshot.ports[0].note = 'extra';
    },
    (n) => {
      n.snapshot.author = '';
    },
    (n) => {
      n.snapshot.parts[0].w = 0;
    },
    (n) => {
      n.snapshot.rights.network = true;
    },
    (n) => {
      n.type = 'unqualified';
    },
  ]) {
    const doc = structuredClone(fixture);
    mutate(doc.nodes[0]);
    assert.equal(h.call('open', { doc }).status, 'rejected');
    assert.deepEqual(h.doc(), before);
  }
});
