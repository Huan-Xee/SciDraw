'use strict';
// Single writer. Runs in JavaScriptCore on the desktop main queue, independent of WebKit.
const Engine = (() => {
  const { fail, assert, clone, num, round, array, obj, point, id, str, keys, color } = G;
  let d,
    list = [],
    selected = [],
    sv = 0,
    busy = null,
    history = [],
    future = [],
    events = [],
    pending = [],
    sessions = new Map(),
    proposals = [],
    enabled = false;
  const uid = () => nativeID(),
    item = (t) => ShapeLibrary.get(t) || list.find((c) => c.type === t);
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  const uint = (n) => Number.isSafeInteger(n) && n >= 0;
  const text = (s) => typeof s === 'string' && s.length > 0;
  const strings = (a, min = 0, max = 1000) => array(a) && a.length >= min && a.length <= max && a.every(text);
  const all = (doc) => [...doc.nodes, ...doc.edges],
    get = (doc, k) => all(doc).find((n) => n.id === k);
  const edge = (from, to, id = uid()) => ({ id, from, to, points: [], routing: 'auto', locked: false });
  const error = (e) => ({
    status: 'rejected',
    committed: false,
    code: e.code || 'INVALID_INPUT',
    message: e.message || String(e),
    ...Object.fromEntries(
      ['opIndex', 'objectId', 'currentRevision', 'baseRevision', 'changedIds', 'nextTool']
        .filter((k) => e[k] !== undefined)
        .map((k) => [k, e[k]]),
    ),
  });
  function blank(w = 156, h = 96, title = '未命名图稿') {
    return {
      format: 'scidraw',
      schemaVersion: 1,
      documentId: uid(),
      revision: 0,
      title,
      boards: [{ id: 'b1', widthMm: w, heightMm: h, profile: 'manuscript-156' }],
      nodes: [],
      edges: [],
      order: [],
    };
  }
  function add(doc, n) {
    doc.nodes.push(n);
    doc.order.push(n.id);
  }
  function demo() {
    const doc = blank(156, 96, '多起点预测 · 采样区间');
    function node(type, x, y, w, h, params = {}, overrides = {}, name) {
      const n = G.makeNode(item('core.' + type), [x, y], params, uid(), 'b1');
      Object.assign(n.frameMm, { w, h });
      n.overrides = overrides;
      n.name = name || params.text || n.name;
      add(doc, n);
      return n;
    }
    node('text', 8, 8, 58, 7, { text: '多起点预测的共享区间' }, { size: 13, weight: 600 }, '图题');
    node('text', 9, 16, 56, 5, { text: 'Multi-origin forecasting' }, { size: 8, ink: '#687D98' }, '英文副题');
    node('shape', 12, 24, 132, 0.45, { shape: 'rect' }, { fill: '#B8C9DC', accent: '#B8C9DC' }, '分隔线');
    const m = node('matrix', 13, 38, 17, 18);
    node('text', 7, 58, 29, 6, { text: '输入序列' }, { size: 8 }, '输入标注');
    const strip = node('strip', 45, 42.5, 98, 9);
    node('text', 11, 81, 49, 6, { text: '两项均以目标段长为分母' }, { size: 7.5, ink: '#687D98' }, '图注');
    node('text', 125, 81, 20, 6, { text: 'Fig. 01' }, { size: 8, weight: 600, ink: G.blue }, '图号');
    doc.edges.push(edge([m.id, 'out'], [strip.id, 'in']));
    return doc;
  }
  function validatePortable(n) {
    const s = n.snapshot;
    assert(
      /^[a-z][a-z0-9_-]*(\.[a-z][a-z0-9_-]*)+@[0-9]+\.[0-9]+\.[0-9]+\/[a-z][a-z0-9_-]*$/.test(n.type),
      '资源标识无效',
    );
    assert(n.snapshotRef === 'snapshots/' + n.id + '.json' && s, '缺少快照', 'PLUGIN_MISSING');
    G.validateSnapshot(s);
    keys(s.rights, 'snapshot shareSnapshot export');
    assert(
      str(s.author) && s.author.trim() && str(s.license) && s.license.trim() && typeof s.digest === 'string',
      '快照来源无效',
    );
    s.ports.forEach((p) => keys(p, 'id direction at'));
    assert(new Set(s.ports.map((p) => p.id)).size === s.ports.length, '快照端口重复', 'INVALID_PORT');
    for (const p of s.parts) {
      if (p.kind === 'path') keys(p, 'kind d stroke fill sw');
      else {
        keys(p, 'kind x y w h r stroke fill sw');
        assert(p.w > 0 && p.h > 0 && (p.r === undefined || num(p.r)), '快照尺寸无效');
      }
      assert(p.sw === undefined || num(p.sw, 0, 20), '快照线宽无效');
    }
    // A missing definition must not turn a parameter into an arbitrary JSON
    // value. Version 1 stores either an illustration or a repeatX strip.
    assert(obj(n.params), '快照参数无效');
    if (Object.keys(n.params).length) G.validateParams({ type: 'core.strip', params: n.params });
  }
  function validate(doc) {
    keys(doc, 'format schemaVersion documentId revision title boards nodes edges order');
    assert(
      doc.format === 'scidraw' &&
        doc.schemaVersion === 1 &&
        id(doc.documentId) &&
        uint(doc.revision) &&
        str(doc.title) &&
        doc.title.trim(),
      '工程格式不受支持',
    );
    assert(array(doc.boards) && doc.boards.length === 1, '当前版本只支持单画板');
    const b = doc.boards[0];
    keys(b, 'id widthMm heightMm profile');
    assert(
      id(b.id) && num(b.widthMm, 10) && num(b.heightMm, 10) && str(b.profile),
      '画板尺寸应在 10 至 1000 mm 之间',
    );
    assert(
      array(doc.nodes) && doc.nodes.length <= 1000 && array(doc.edges) && doc.edges.length <= 3000,
      '超过节点或连线数量上限',
    );
    const ids = all(doc).map((n) => n?.id);
    assert(ids.every(id) && new Set(ids).size === ids.length, '重复或非法对象标识');
    assert(array(doc.order) && doc.order.length === doc.nodes.length, '绘制顺序无效');
    const ordered = new Set(doc.order);
    assert(ordered.size === doc.order.length && doc.nodes.every((n) => ordered.has(n.id)), '绘制顺序无效');
    for (const n of doc.nodes) {
      keys(
        n,
        'id boardId parentId type name params frameMm rotationDeg locks styleRef overrides snapshotRef snapshot',
      );
      assert(
        n.boardId === b.id &&
          n.parentId === null &&
          n.rotationDeg === 0 &&
          str(n.name) &&
          str(n.type) &&
          n.styleRef === 'paper',
        '节点元数据无效',
      );
      keys(n.frameMm, 'x y w h');
      const { x, y, w, h } = n.frameMm;
      if (
        !num(w, 0.05) ||
        !num(h, 0.05) ||
        !num(x) ||
        !num(y) ||
        x + w > b.widthMm + 0.0001 ||
        y + h > b.heightMm + 0.0001
      )
        fail('LAYOUT_BLOCKED', n.name + ' 超出画板，请移回画板内或增大画板', { objectId: n.id });
      keys(n.locks, 'position params style');
      assert(
        ['position', 'params', 'style'].every((k) => typeof n.locks[k] === 'boolean'),
        '对象锁无效',
      );
      keys(n.overrides, 'fill ink accent size weight');
      for (const [k, v] of Object.entries(n.overrides))
        assert(
          k === 'size' ? num(v, 3, 96) : k === 'weight' ? [400, 500, 600, 700].includes(v) : color(v),
          '样式字段无效',
        );
      const def = item(n.type);
      if (n.type.startsWith('core.'))
        assert(def && n.snapshot === undefined && n.snapshotRef === undefined, '未识别的内置组件');
      else validatePortable(n);
      G.validateParams(n, def?.digest === n.snapshot?.digest ? def : null);
    }
    const linked = new Set();
    for (const e of doc.edges) {
      keys(e, 'id from to points routing locked color');
      assert(
        [e.from, e.to].every((a) => array(a) && a.length === 2 && a.every(id)) &&
          array(e.points) &&
          e.points.length <= 32 &&
          e.points.every(point) &&
          typeof e.locked === 'boolean' &&
          (e.color === undefined || color(e.color)) &&
          e.routing === (e.points.length ? 'manual' : 'auto'),
        '无效连线',
      );
      const k = e.to.join('/');
      assert(!linked.has(k), '该输入端口已有连接', 'INVALID_PORT');
      linked.add(k);
    }
    return G.scene(doc);
  }
  function reset(doc, sel = []) {
    if (doc?.format === 'sfig') doc = { ...doc, format: 'scidraw' };
    const scene = validate(doc);
    const snapshots = new Set(doc.nodes.filter((n) => n.snapshot).map((n) => n.id));
    if (snapshots.size) {
      scene.parts = scene.parts.filter((p) => snapshots.has(p.id));
      const issue = JSON.parse(nativeCheck(JSON.stringify(scene))).find((v) => v.severity === 'error');
      if (issue) fail('INVALID_INPUT', issue.message || '快照图元无效', { objectId: issue.objectId });
    }
    d = clone(doc);
    selected = sel;
    sv++;
    busy = null;
    history = [];
    future = [];
    events = [];
    disconnect();
  }
  function select(ids) {
    assert(array(ids) && ids.every((k) => get(d, k)), '对象不存在');
    if (!same(ids, selected)) {
      selected = [...new Set(ids)];
      sv++;
    }
  }
  function diff(a, b) {
    const before = new Map(all(a).map((n) => [n.id, n])),
      after = new Map(all(b).map((n) => [n.id, n]));
    return {
      created: [...after.keys()].filter((k) => !before.has(k)),
      updated: [...after.keys()].filter((k) => before.has(k) && !same(before.get(k), after.get(k))),
      deleted: [...before.keys()].filter((k) => !after.has(k)),
      rerouted: b.edges
        .filter((e) => before.has(e.id) && !same(G.route(a, before.get(e.id)), G.route(b, e)))
        .map((e) => e.id),
    };
  }
  function record(doc, author, label, action = 'edit') {
    assert(uint(d.revision + 1), '修订号超出可保存范围');
    validate(doc);
    const change = diff(d, doc);
    if (same({ ...d, revision: 0 }, { ...doc, revision: 0 })) fail('NO_CHANGE', '内容没有变化');
    const next = { ...doc, revision: d.revision + 1 };
    const entry = {
      author,
      label,
      diff: change,
      transactionId: 'tx-' + next.revision,
      revision: next.revision,
    };
    assert(nativeJournal(JSON.stringify(next)), '恢复副本写入失败，已保留原图，请检查磁盘空间', 'FILE_ERROR');
    if (action === 'edit') {
      history.push({ entry, doc: d });
      future = [];
    }
    if (action === 'undo') {
      future.push({ entry: history.pop().entry, doc: d });
    }
    if (action === 'redo') {
      history.push({ entry: future.pop().entry, doc: d });
    }
    if (history.length > 50) history.shift();
    events.push(entry);
    if (events.length > 200) events.shift();
    d = next;
    select(selected.filter((k) => get(d, k)));
    return entry;
  }
  function revert(redo = false, client = '手动') {
    const source = redo ? future : history;
    assert(source.length, '没有可撤销的操作', 'NO_HISTORY');
    const { entry, doc } = source.at(-1);
    return record(doc, client, (redo ? '重做' : '撤销') + ' · ' + entry.label, redo ? 'redo' : 'undo');
  }
  function build(ops, agent = false) {
    assert(array(ops) && ops.length > 0 && ops.length <= 200, '每批允许 1–200 项操作');
    const doc = clone(d),
      b = doc.boards[0],
      local = new Map(),
      created = [],
      resolve = (k) => local.get(k) || k;
    function bind(op, k) {
      if (op.bind !== undefined) {
        assert(
          str(op.bind, 80) && /^\$[a-zA-Z0-9_-]+$/.test(op.bind) && !local.has(op.bind),
          '临时名无效或重复',
        );
        local.set(op.bind, k);
      }
    }
    function template(op) {
      const def = item(op.type);
      assert(def?.kind === 'template', '未找到模板');
      const map = new Map(),
        offset = op.atMm || [0, 0];
      for (const p of def.definition.nodes) {
        const c = item(p.type.replace(/^self:/, op.type.split('/')[0] + '/'));
        const n = G.makeNode(
          c,
          p.atMm.map((v, j) => v + offset[j]),
          p.params || {},
          uid(),
          b.id,
        );
        add(doc, n);
        created.push(n.id);
        map.set(p.id, n.id);
      }
      for (const e of def.definition.edges)
        doc.edges.push(edge([map.get(e.from[0]), e.from[1]], [map.get(e.to[0]), e.to[1]]));
    }
    function run(op) {
      assert(obj(op) && typeof op.op === 'string', '操作格式无效');
      const key = resolve(op.id),
        n = get(doc, key),
        c = item(n?.type),
        p = op.patch;
      const requireNode = () => assert(n?.frameMm, '未找到节点', 'NOT_FOUND');
      const available = () =>
        assert(
          c && (!n.snapshot || c.digest === n.snapshot.digest),
          '缺少原版本插件，当前仅显示快照',
          'PLUGIN_MISSING',
        );
      const lock = (k) => assert(!n.locks[k], '对象已锁定，请先在属性面板解锁', 'OBJECT_LOCKED');
      if (agent)
        assert(
          [
            'node.setParams',
            'node.setText',
            'node.move',
            'node.create',
            'edge.connect',
            'edge.setWaypoints',
            'layout.reflow',
          ].includes(op.op),
          '该操作需要在编辑器中执行',
          'SCOPE_DENIED',
        );
      switch (op.op) {
        case 'node.create': {
          keys(op, 'op bind type atMm params');
          const def = item(op.type);
          assert(def && def.kind !== 'template', '组件不可用', 'PLUGIN_MISSING');
          const xy =
            op.atMm === undefined
              ? [(b.widthMm - def.sizeMm[0]) / 2, (b.heightMm - def.sizeMm[1]) / 2]
              : op.atMm;
          assert(point(xy) && (op.params === undefined || obj(op.params)), '请检查位置与参数');
          const x = G.makeNode(def, xy, op.params || {}, uid(), b.id);
          add(doc, x);
          bind(op, x.id);
          created.push(x.id);
          break;
        }
        case 'template.insert':
          template(op);
          break;
        case 'edge.connect': {
          keys(op, 'op bind from to');
          assert(
            [op.from, op.to].every((a) => strings(a, 2, 2)),
            '端点格式错误',
          );
          const e = edge([resolve(op.from[0]), op.from[1]], [resolve(op.to[0]), op.to[1]]);
          doc.edges.push(e);
          bind(op, e.id);
          created.push(e.id);
          break;
        }
        case 'node.setParams':
        case 'node.setText': {
          requireNode();
          available();
          lock('params');
          let patch = p;
          if (op.op === 'node.setText') {
            keys(op, 'op id text');
            patch = { ['title' in n.params ? 'title' : 'text']: op.text };
          } else keys(op, 'op id patch');
          assert(obj(patch) && Object.keys(patch).length, '缺少参数');
          n.params = { ...n.params, ...patch };
          G.refresh(n, c);
          break;
        }
        case 'node.move': {
          keys(op, 'op id atMm');
          requireNode();
          lock('position');
          assert(point(op.atMm), '位置无效', 'LAYOUT_BLOCKED');
          const [x, y] = op.atMm.map(round);
          Object.assign(n.frameMm, { x, y });
          break;
        }
        case 'node.resize': {
          requireNode();
          lock('position');
          assert(!n.snapshot, '插件尺寸由资源定义');
          keys(p, 'w h');
          Object.assign(n.frameMm, p);
          break;
        }
        case 'node.rename':
          requireNode();
          assert(str(op.name) && op.name.trim(), '名称不能为空');
          n.name = op.name;
          break;
        case 'style.patch':
          requireNode();
          lock('style');
          if (n.snapshot) available();
          n.overrides = { ...n.overrides, ...p };
          G.refresh(n, c);
          break;
        case 'lock.patch':
          if (n.from) n.locked = p.position;
          else n.locks = { ...n.locks, ...p };
          break;
        case 'edge.setWaypoints': {
          keys(op, 'op id points');
          assert(n?.from, '未找到连线');
          assert(!n.locked, '连线已锁定', 'OBJECT_LOCKED');
          assert(array(op.points) && op.points.length <= 32 && op.points.every(point), '折点位置无效');
          n.points = op.points.map((pt) => pt.map(round));
          n.routing = n.points.length ? 'manual' : 'auto';
          break;
        }
        case 'layout.reflow': {
          keys(op, 'op targetIds direction sameColumn preserveManual');
          assert(
            strings(op.targetIds, 1) &&
              op.targetIds.every((k) => get(doc, resolve(k))?.frameMm) &&
              op.preserveManual === true,
            '需要有效目标并保留手工折点',
          );
          assert(op.direction === undefined || op.direction === 'right', '当前仅支持向右排列');
          // Retain legal existing frames. Arrange only newly created chains, in topological levels.
          const targets = op.targetIds.map(resolve);
          assert(new Set(targets).size === targets.length, '排版目标重复');
          if (op.sameColumn !== undefined)
            assert(
              array(op.sameColumn) &&
                op.sameColumn.length <= 1000 &&
                op.sameColumn.every(
                  (row) => strings(row, 2) && row.every((k) => targets.includes(resolve(k))),
                ),
              '同列对象不在目标内',
            );
          if (targets.every((k) => created.includes(k))) {
            const levels = new Map(),
              waiting = new Set(targets);
            while (waiting.size) {
              const prior = waiting.size;
              for (const k of waiting) {
                const parents = doc.edges
                  .filter((e) => e.to[0] === k && targets.includes(e.from[0]))
                  .map((e) => e.from[0]);
                if (parents.every((j) => levels.has(j))) {
                  levels.set(k, Math.max(0, ...parents.map((j) => levels.get(j) + 1)));
                  waiting.delete(k);
                }
              }
              assert(waiting.size < prior, '存在环路，无法排列', 'LAYOUT_BLOCKED');
            }
            const cols = Math.max(...levels.values()) + 1;
            for (let j = 0; j < cols; j++) {
              const col = targets.filter((k) => levels.get(k) === j);
              col.forEach((k, i) => {
                const f = get(doc, k).frameMm;
                assert(
                  f.w + 4 <= b.widthMm / cols && f.h + 4 <= b.heightMm / col.length,
                  '画板空间不足',
                  'LAYOUT_BLOCKED',
                );
                f.x = round(((j + 0.5) * b.widthMm) / cols - f.w / 2);
                f.y = round(((i + 0.5) * b.heightMm) / col.length - f.h / 2);
              });
            }
          }
          for (const row of op.sameColumn || []) {
            const columns = row.map((k) => {
              const f = get(doc, resolve(k)).frameMm;
              return f.x + f.w / 2;
            });
            assert(
              Math.max(...columns) - Math.min(...columns) <= 0.00101,
              '无法满足同列约束，请调整目标或画板',
              'LAYOUT_BLOCKED',
            );
          }
          break;
        }
        case 'board.setSize':
          keys(p, 'widthMm heightMm');
          Object.assign(b, p);
          break;
        case 'document.rename':
          doc.title = op.title;
          break;
        case 'object.delete': {
          assert(
            n &&
              !n.locked &&
              !n.locks?.position &&
              !n.locks?.params &&
              !doc.edges.some((e) => e.locked && (e.from[0] === key || e.to[0] === key)),
            '请先解锁对象与连线',
            'OBJECT_LOCKED',
          );
          doc.nodes = doc.nodes.filter((x) => x.id !== key);
          doc.order = doc.order.filter((k) => k !== key);
          doc.edges = doc.edges.filter((e) => e.id !== key && e.from[0] !== key && e.to[0] !== key);
          break;
        }
        default:
          fail('INVALID_INPUT', '不支持的操作 ' + op.op);
      }
    }
    ops.forEach((op, i) => {
      try {
        run(op);
      } catch (e) {
        e.opIndex = i;
        throw e;
      }
    });
    validate(doc);
    for (const e of d.edges.filter((e) => e.locked))
      assert(
        get(doc, e.id) && same(G.route(d, e), G.route(doc, get(doc, e.id))),
        '该操作将移动固定连线',
        'OBJECT_LOCKED',
      );
    return { doc, created, idMap: Object.fromEntries(local) };
  }
  function disconnect() {
    sessions.clear();
    pending = [];
    proposals = [];
  }
  function revoke(client) {
    sessions.delete(client);
    pending = pending.filter((k) => k !== client);
    proposals = proposals.filter((p) => p.client !== client);
  }
  function expire() {
    const now = Date.now();
    for (const [k, s] of sessions) if (now >= s.until) revoke(k);
    proposals = proposals.filter((p) => {
      const s = sessions.get(p.client),
        cached = s?.requests.get(p.requestId);
      if (!cached || s !== p.grant) return false;
      if (now >= p.expires || p.catalog !== list) {
        const message =
          p.catalog !== list ? '组件库已更新，请重新预览' : '预览已过期，请用新请求编号重新预览';
        cached.result = {
          status: 'rejected',
          committed: false,
          requestId: p.requestId,
          code: 'STALE_PREVIEW',
          message,
        };
        return false;
      }
      // Keep a superseded proposal visible for comparison until its deadline.
      // The external caller must still receive a terminal status immediately.
      if (p.revision !== d.revision || p.version !== sv) {
        cached.result = {
          status: 'rejected',
          committed: false,
          requestId: p.requestId,
          code: 'STALE_PREVIEW',
          message: '画布或选区已变化，请重新读取后预览',
          currentRevision: d.revision,
        };
      }
      return true;
    });
  }
  function state() {
    expire();
    return {
      doc: d,
      catalog: list,
      selected,
      selectionVersion: sv,
      undo: !!history.length,
      redo: !!future.length,
      events,
      enabled,
      pending,
      access: [...sessions.values()].map(({ client, mode, ids, version, until }) => ({
        client,
        mode,
        ids,
        until,
        valid: version === sv,
      })),
      proposals: proposals.map(({ client, requestId, expires, revision, version, summary, ops, plan }) => {
        // The candidate is local to the desktop inspector. Never put it in IPC responses.
        const valid = revision === d.revision && version === sv;
        const preview =
          valid && plan.doc.nodes.length <= 100 && plan.doc.edges.length <= 150 ? plan.doc : null;
        return { client, requestId, expires, revision, summary, ops, valid, preview };
      }),
    };
  }
  function allow(client, mode) {
    assert(
      enabled && pending.includes(client) && ['read', 'preview', 'apply'].includes(mode),
      '连接请求已失效',
    );
    pending = pending.filter((x) => x !== client);
    sessions.set(client, {
      client,
      mode,
      ids: [...selected],
      version: sv,
      until: Date.now() + 1800000,
      allowCreate: mode !== 'read' && !all(d).length,
      requests: new Map(),
      owned: new WeakSet(),
    });
  }
  const scope = (s, id) => s.ids.includes(id);
  function filtered(entry, s) {
    const diff = Object.fromEntries(
      Object.entries(entry.diff).map(([k, v]) => [k, v.filter((x) => scope(s, x))]),
    );
    return {
      transactionId: entry.transactionId,
      revision: entry.revision,
      author: entry.author === '手动' ? 'human' : 'agent',
      diff,
    };
  }
  function visible(s) {
    return all(d)
      .filter((n) => scope(s, n.id))
      .map((n) => {
        if (n.from) return { id: n.id, points: n.points, locked: n.locked, routing: n.routing };
        const { id, type, name, frameMm, params, locks } = n;
        return {
          id,
          type,
          name,
          frameMm,
          params,
          locks,
          ports: G.ports(n),
          editable: !n.snapshot || item(type)?.digest === n.snapshot.digest,
        };
      });
  }
  function revision(s, a) {
    assert(uint(a.baseRevision), '修订号无效');
    if (a.baseRevision !== d.revision) {
      const visible =
        s.version === sv
          ? events
              .filter((e) => e.revision > a.baseRevision)
              .flatMap((e) => Object.values(filtered(e, s).diff).flat())
          : [];
      fail('REVISION_CONFLICT', '画布已经修改，请重新读取', {
        currentRevision: d.revision,
        baseRevision: a.baseRevision,
        changedIds: [...new Set(visible)],
        nextTool: 'scidraw_changes',
      });
    }
    const supplied = a.scope ? a.scope.selectionVersion : a.selectionVersion;
    const blankDraft = s.allowCreate && a.scope?.allowCreate === true && !all(d).length;
    assert(
      s.version === sv && (supplied === sv || (supplied === undefined && blankDraft)),
      '选区已变化，请重新授权',
      'SELECTION_CHANGED',
    );
    assert(!busy, '正在手动调整对象', 'OBJECT_BUSY');
  }
  function values(doc, ids) {
    return Object.fromEntries(
      doc.nodes
        .filter((n) => ids.includes(n.id) && n.params.count !== undefined)
        .map((n) => [n.id, { ...n.params, normal: n.params.count - n.params.highlight }]),
    );
  }
  function preflight(doc, ids) {
    const s = G.scene(doc),
      allowed = new Set(ids);
    s.boardId = doc.boards[0].id;
    s.parts = s.parts.filter((p) => allowed.has(p.id));
    const issues = s.parts.length ? JSON.parse(nativeCheck(JSON.stringify(s))) : [];
    return {
      errors: issues.filter((v) => v.severity === 'error'),
      warnings: issues.filter((v) => v.severity !== 'error'),
    };
  }
  function finish(s, a, plan) {
    assert(sessions.get(s.client) === s && Date.now() < s.until, '会话已过期', 'SESSION_EXPIRED');
    revision(s, a);
    const entry = record(plan.doc, s.client, '外部修改 · ' + a.ops.length + ' 项');
    s.owned.add(entry);
    s.ids.push(...plan.created);
    s.until = Date.now() + 1800000;
    return {
      status: 'committed',
      requestId: a.requestId,
      documentId: d.documentId,
      ...filtered(entry, s),
      idMap: plan.idMap,
      values: values(d, s.ids),
      checks: plan.checks,
      undoable: true,
      committed: true,
    };
  }
  // BridgeContract rejects oversized bodies, duplicate JSON keys and invalid
  // input schemas before IPC. Recheck scope against the live document here.
  function checkScope(s, r, ops) {
    keys(r, 'boardId nodeIds edgeIds selectionVersion edgePolicy allowCreate');
    const edges = r.edgeIds === undefined ? [] : r.edgeIds;
    assert(
      strings(r.nodeIds) &&
        strings(edges, 0, 3000) &&
        ['incident-routes', 'created-only'].includes(r.edgePolicy),
      '操作范围无效',
    );
    assert(
      (r.allowCreate === undefined || typeof r.allowCreate === 'boolean') &&
        (uint(r.selectionVersion) ||
          (r.selectionVersion === undefined && !r.nodeIds.length && !edges.length)),
      '授权参数无效',
    );
    assert(r.boardId === d.boards[0].id, '画板未获授权', 'SCOPE_DENIED');
    const ids = [...r.nodeIds, ...edges],
      allowed = new Set(ids);
    const nodesInDoc = new Set(d.nodes.map((n) => n.id)),
      edgesInDoc = new Set(d.edges.map((e) => e.id));
    assert(
      ids.every((k) => scope(s, k)) &&
        r.nodeIds.every((k) => nodesInDoc.has(k)) &&
        edges.every((k) => edgesInDoc.has(k)),
      '只能操作授权对象',
      'SCOPE_DENIED',
    );
    const creating = s.allowCreate && r.allowCreate === true && !all(d).length;
    for (const o of ops) {
      assert(obj(o) && text(o.op), '操作格式无效');
      const refs =
        o.op === 'edge.connect'
          ? [o.from?.[0], o.to?.[0]]
          : o.op === 'layout.reflow'
            ? o.targetIds
            : o.op === 'node.create'
              ? []
              : [o.id];
      if (o.op === 'node.create' || o.op === 'edge.connect')
        assert(creating, '只有空白画板允许新建', 'SCOPE_DENIED');
      if (o.op === 'edge.setWaypoints' && r.edgePolicy === 'created-only')
        assert(creating, '不可修改已有连线', 'SCOPE_DENIED');
      assert(
        array(refs) &&
          refs.every((k) => allowed.has(k) || (creating && typeof k === 'string' && k.startsWith('$'))),
        '操作超出选区',
        'SCOPE_DENIED',
      );
    }
    return allowed;
  }
  function checkDelta(r, allowed, plan) {
    const delta = diff(d, plan.doc);
    // Moving a selected obstacle can implicitly redirect a connection between
    // two unrelated objects. An incident-routes policy must not permit that.
    const permittedRoute = (k) => {
      const e = get(d, k);
      return r.edgePolicy === 'incident-routes' && [k, e.from[0], e.to[0]].some((id) => allowed.has(id));
    };
    assert(
      delta.updated.every((k) => allowed.has(k)) &&
        !delta.deleted.length &&
        delta.created.every((k) => plan.created.includes(k)) &&
        delta.rerouted.every(permittedRoute),
      '修改超过授权范围',
      'SCOPE_DENIED',
    );
    assert(
      delta.created.length || delta.updated.length || delta.rerouted.length,
      '内容没有变化',
      'NO_CHANGE',
    );
  }
  function change(s, a) {
    assert(s.mode !== 'read', '只有读取权限', 'SCOPE_DENIED');
    assert(str(a.requestId) && a.requestId.length, '请求编号无效');
    const old = s.requests.get(a.requestId);
    // Different JSON encoders may reorder object fields. Array order matters.
    const body = JSON.stringify(a, (_, v) =>
      obj(v)
        ? Object.fromEntries(
            Object.keys(v)
              .sort()
              .map((k) => [k, v[k]]),
          )
        : v,
    );
    if (old) {
      assert(s.version === sv, '选区已变更', 'SELECTION_CHANGED');
      assert(old.body === body, '请求编号已被其他内容使用', 'REQUEST_ID_REUSED');
      return old.result;
    }
    let result;
    try {
      keys(a, 'apiVersion requestId documentId baseRevision mode scope ops checks');
      assert(
        a.apiVersion === 1 && ['preview', 'apply'].includes(a.mode) && a.documentId === d.documentId,
        '版本或文档不匹配',
        'SCOPE_DENIED',
      );
      assert(
        a.checks === undefined ||
          (strings(a.checks) && a.checks.every((v) => ['geometry', 'bounds', 'ports', 'fonts'].includes(v))),
        '检查项无效',
      );
      assert(array(a.ops) && a.ops.length > 0 && a.ops.length <= 200, '每批允许 1–200 项操作');
      revision(s, a);
      const ids = checkScope(s, a.scope, a.ops);
      const plan = build(a.ops, true);
      checkDelta(a.scope, ids, plan);
      const relevant = [...ids, ...plan.created];
      plan.checks = preflight(plan.doc, relevant);
      assert(!plan.checks.errors.length, '图形预检未通过', 'CHECK_FAILED');
      if (s.mode === 'preview' || a.mode === 'preview') {
        assert(proposals.length < 10, '请先处理已有的预览');
        const summary = values(plan.doc, relevant);
        proposals.push({
          client: s.client,
          grant: s,
          catalog: list,
          requestId: a.requestId,
          expires: Date.now() + 300000,
          revision: d.revision,
          version: sv,
          plan,
          a,
          summary,
          ops: a.ops,
        });
        result = {
          status: 'pending',
          requestId: a.requestId,
          values: summary,
          checks: plan.checks,
          idMap: plan.idMap,
          committed: false,
        };
      } else result = finish(s, a, plan);
    } catch (e) {
      result = { ...error(e), requestId: a.requestId, documentId: d.documentId };
      if (result.objectId && !scope(s, result.objectId)) {
        delete result.objectId;
        result.message = '修改影响授权范围外的图元，请调整位置或缩小修改范围';
      }
    }
    s.requests.set(a.requestId, { body, result });
    // Keep pending approvals pinned even during bursts of newer requests.
    if (s.requests.size > 500) {
      for (const k of [...s.requests.keys()].slice(0, -500)) {
        if (!proposals.some((p) => p.grant === s && p.requestId === k)) s.requests.delete(k);
      }
    }
    return result;
  }
  function decide(client, requestId, accept) {
    expire();
    const p = proposals.find((p) => p.client === client && p.requestId === requestId),
      s = sessions.get(client);
    assert(p && s && p.grant === s && s.requests.has(requestId), '预览已失效', 'NOT_FOUND');
    assert(typeof accept === 'boolean', '请确认或拒绝预览');
    const result = accept ? finish(s, p.a, p.plan) : { status: 'cancelled', requestId, committed: false };
    s.requests.get(requestId).result = result;
    proposals = proposals.filter((x) => x !== p);
    return result;
  }
  const readFields = {
    context: '',
    catalog: ' query',
    read: ' ids',
    changes: ' since',
    result: ' requestId',
    check: ' profile',
  };
  function remote({ client, tool, args: a }) {
    expire();
    assert(text(client) && obj(a), '连接信息或参数无效');
    const s = sessions.get(client);
    if (tool === 'doctor') {
      assert(!Object.keys(a).length, '诊断无需参数');
      return { status: 'ok', apiVersion: 1, available: enabled, authorized: !!s && s.version === sv };
    }
    assert(enabled, '请在工作台启用外部连接', 'SCOPE_DENIED');
    if (!s) {
      if (!pending.includes(client) && pending.length < 8) pending.push(client);
      fail('PAIRING_REQUIRED', '请在工作台的外部 Agent 面板允许此次连接');
    }
    assert(a.documentId === undefined || a.documentId === d.documentId, '无权读取其他文档', 'SCOPE_DENIED');
    if (tool === 'change') return change(s, a);
    if (tool === 'undo') {
      keys(a, 'documentId baseRevision selectionVersion transactionId');
      assert(uint(a.selectionVersion) && text(a.transactionId), '请提供事务编号和选区版本');
      revision(s, a);
      const h = history.at(-1);
      // A process can reconnect under the same client label. Ownership belongs
      // to the exact grant that committed the entry, not to the process label.
      assert(
        a.documentId === d.documentId &&
          h &&
          s.mode === 'apply' &&
          s.owned.has(h.entry) &&
          h.entry.transactionId === a.transactionId &&
          h.entry.revision === d.revision,
        '只允许撤销本次授权最近提交且之后未被编辑的事务',
        'SCOPE_DENIED',
      );
      const result = filtered(revert(false, client), s);
      s.until = Date.now() + 1800000;
      return { status: 'committed', committed: true, ...result };
    }
    assert(s.version === sv, '选区已变化，请重新配对', 'SELECTION_CHANGED');
    if (tool === 'cancel') keys(a, 'documentId requestId');
    else {
      assert(Object.hasOwn(readFields, tool), '未开放此工具', 'INVALID_TOOL');
      keys(a, 'documentId revision' + readFields[tool]);
    }
    assert(
      (a.revision === undefined || uint(a.revision)) &&
        (a.query === undefined || typeof a.query === 'string') &&
        (a.profile === undefined || text(a.profile)) &&
        (a.ids === undefined || strings(a.ids)),
      '读取参数无效',
    );
    if (tool === 'cancel' || tool === 'result') assert(text(a.requestId), '请提供请求编号');
    if (tool === 'changes') assert(uint(a.since), '请提供起始修订号');
    assert(a.revision === undefined || a.revision === d.revision, '修订已变化', 'REVISION_CONFLICT');
    const base = { status: 'ok', documentId: d.documentId, revision: d.revision, selectionVersion: sv };
    switch (tool) {
      case 'context':
        return {
          ...base,
          apiVersion: 1,
          board: d.boards[0],
          selection: visible(s).slice(0, 40),
          scope: {
            boardId: d.boards[0].id,
            nodeIds: d.nodes.filter((n) => scope(s, n.id)).map((n) => n.id),
            edgeIds: d.edges.filter((e) => scope(s, e.id)).map((e) => e.id),
            selectionVersion: sv,
            edgePolicy: 'incident-routes',
            allowCreate: s.allowCreate && !all(d).length,
          },
          permission: s.mode,
          expiresAt: s.until,
        };
      case 'read':
        assert(!a.ids || (array(a.ids) && a.ids.every((k) => scope(s, k))), '访问超出授权', 'SCOPE_DENIED');
        return {
          ...base,
          objects: visible(s)
            .filter((n) => !a.ids || a.ids.includes(n.id))
            .slice(0, 40),
        };
      case 'catalog':
        return {
          ...base,
          items: list
            .concat(ShapeLibrary.items)
            .filter(
              (c) =>
                !a.query ||
                [c.label, c.type, c.group, c.source, ...c.tags]
                  .join(' ')
                  .toLowerCase()
                  .includes(String(a.query).toLowerCase()),
            )
            .slice(0, 40)
            .map(({ type, label, kind, sizeMm, defaults, definition, ports }) => ({
              type,
              label,
              kind,
              sizeMm,
              defaults,
              parameters: definition?.parameters,
              ports,
            })),
        };
      case 'changes':
        assert(
          Number.isInteger(a.since) && a.since >= d.revision - events.length && a.since <= d.revision,
          '请重新获取上下文',
          'RESYNC_REQUIRED',
        );
        return { ...base, changes: events.filter((e) => e.revision > a.since).map((e) => filtered(e, s)) };
      case 'result':
        assert(s.requests.has(a.requestId), '未找到请求', 'NOT_FOUND');
        return s.requests.get(a.requestId).result;
      case 'check':
        return { ...base, checks: preflight(d, s.ids) };
      case 'cancel':
        return decide(client, a.requestId, false);
      default:
        fail('INVALID_INPUT', '未开放此工具');
    }
  }
  function dispatch(a) {
    try {
      switch (a.action) {
        case 'init':
          list = G.catalog(a.packs || []);
          {
            const doc = demo();
            reset(doc, [doc.nodes.find((n) => n.type === 'core.strip').id]);
          }
          break;
        case 'plugins':
          list = G.catalog(a.packs);
          break;
        case 'open':
          reset(a.doc);
          break;
        case 'new':
          reset(a.demo ? demo() : blank(a.width, a.height, a.title));
          break;
        case 'state':
          return state();
        case 'scene':
          return G.scene(d);
        case 'doc':
          return d;
        case 'select':
          select(a.ids);
          break;
        case 'busy':
          busy = a.id || null;
          break;
        case 'edit': {
          assert(a.revision === d.revision, '图稿已更新，请重新操作', 'REVISION_CONFLICT');
          const plan = build(a.ops);
          record(plan.doc, '手动', a.label || '编辑');
          if (plan.created.length) select(plan.created);
          break;
        }
        case 'undo':
        case 'redo':
          revert(a.action === 'redo');
          break;
        case 'bridge':
          enabled = a.enabled;
          disconnect();
          break;
        case 'allow':
          allow(a.client, a.mode);
          break;
        case 'deny':
          revoke(a.client);
          break;
        case 'decide':
          return decide(a.client, a.requestId, a.accept);
        case 'remote':
          return remote(a);
        default:
          fail('INVALID_INPUT', '未知操作');
      }
      return { status: 'ok', revision: d.revision };
    } catch (e) {
      return error(e);
    }
  }
  return { dispatch };
})();
function handleJSON(input) {
  return JSON.stringify(Engine.dispatch(JSON.parse(input)));
}
