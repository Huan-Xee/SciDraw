'use strict';
// All coordinates are board millimetres. Text positions are alphabetic baselines.
const G = (() => {
  const ink = '#253653',
    gray = '#63748A',
    blue = '#215B9C',
    pale = '#CEDBE8',
    pt = 25.4 / 72;
  const round = (n) => Math.round(n * 1000) / 1000,
    clone = (o) => JSON.parse(JSON.stringify(o));
  function fail(code, message, extra = {}) {
    throw Object.assign(new Error(message), { code, ...extra });
  }
  function assert(test, message, code = 'INVALID_INPUT') {
    if (!test) fail(code, message);
  }
  const array = Array.isArray,
    obj = (o) => o !== null && typeof o === 'object' && !array(o);
  const str = (x, l = 200) => typeof x === 'string' && x.length <= l && !/[\x00-\x1f]/.test(x);
  const id = (x) =>
    str(x, 80) &&
    /^[A-Za-z0-9][A-Za-z0-9_.-]*$/.test(x) &&
    !['constructor', 'prototype', '__proto__'].includes(x);
  const num = (x, min = 0, max = 1000) => Number.isFinite(x) && x >= min && x <= max;
  const point = (p) => array(p) && p.length === 2 && p.every((x) => num(x));
  const color = (c) => /^#[a-fA-F0-9]{6}$/.test(c) && typeof c === 'string';
  const keys = (o, fields) => {
    assert(obj(o), '需要对象格式');
    for (const k of Object.keys(o)) assert(fields.split(' ').includes(k), '未知字段 ' + k);
  };
  const port = (id, direction, x, y = 0.5) => ({ id, direction, at: [x, y] });
  const io = [port('in', 'in', 0), port('out', 'out', 1)];
  const builtins = [
    ['strip', '区间采样带', 96, 9, { count: 25, highlight: 12 }, '共享 采样 序列 sampling strip'],
    ['matrix', '矩阵叠片', 18, 20, { layers: 3, rows: 4, columns: 4 }, '矩阵 叠片 matrix'],
    ['block', '处理模块', 25, 12, { title: '处理模块' }, '模块 block 流程'],
    ['operator', '运算节点', 13, 13, { kind: 'concat', inputCount: 2, title: '拼接' }, '加法 拼接 operator'],
    ['shape', '矩形', 24, 14, { shape: 'rect' }, '基础 矩形 rect'],
    ['ellipse', '椭圆', 20, 14, { shape: 'ellipse' }, '基础 圆形 circle'],
    ['text', '文字', 36, 7, { text: '双击编辑文字' }, '基础 文字 text'],
    ['math', '公式', 36, 9, { text: 'x_{i}^{2} + y_{i}^{2}' }, '基础 公式 math tex'],
  ].map(([k, label, w, h, defaults, tags]) => ({
    type: 'core.' + k,
    label,
    kind: 'component',
    sizeMm: [w, h],
    defaults,
    tags: tags.split(' '),
  }));
  function catalog(packs) {
    return builtins.concat(
      packs.flatMap((p) =>
        p.contributes.map((c) => ({
          type: p.key + '/' + c.id,
          label: c.label,
          kind: c.kind,
          sizeMm: c.sizeMm || c.definition.sizeMm || c.definition.boardMm,
          tags: c.tags,
          source: p.name,
          digest: p.digest,
          author: p.author,
          license: p.license,
          rights: p.rights,
          definition: c.definition,
          ports: c.ports || c.definition.ports || [],
          defaults: Object.fromEntries(
            Object.entries(c.definition.parameters || {}).map(([k, v]) => [k, v.default]),
          ),
        })),
      ),
    );
  }
  function ports(n) {
    if (n.snapshot) return n.snapshot.ports;
    if (n.type.startsWith('core.lib-')) return ShapeLibrary.get(n.type).ports;
    if (['core.text', 'core.math'].includes(n.type)) return [];
    const p = n.params;
    if (n.type === 'core.block' || n.type === 'core.operator') {
      const inputs =
        n.type === 'core.operator'
          ? Array.from({ length: p.inputCount }, (_, i) => 'in' + (i + 1))
          : p.inputs || ['in'];
      return [
        ...inputs.map((s, i) => port(s, 'in', 0, (i + 1) / (inputs.length + 1))),
        ...(p.outputs || ['out']).map((s, i, a) => port(s, 'out', 1, (i + 1) / (a.length + 1))),
      ];
    }
    return io;
  }
  function endpoint(n, key, dir) {
    const p = ports(n).find((p) => p.id === key && (p.direction === dir || p.direction === 'both'));
    assert(p, '端口不存在或方向不匹配', 'INVALID_PORT');
    const { x, y, w, h } = n.frameMm;
    return [round(x + p.at[0] * w), round(y + p.at[1] * h)];
  }
  function validateParams(n, item) {
    const p = n.params,
      int = (v, l, h) => Number.isInteger(v) && num(v, l, h);
    if (n.type === 'core.strip' || (item?.kind === 'component' && item.definition)) {
      keys(p, 'count highlight');
      const def = item?.definition?.parameters;
      for (const key of ['count', 'highlight']) {
        const { min, max } = def?.[key] || { min: key === 'count' ? 1 : 0, max: 100 };
        assert(
          int(p[key], min, max),
          (key === 'count' ? '总格数' : '高亮格数') + '请输入 ' + min + ' 至 ' + max + ' 的整数',
          'PARAM_RANGE',
        );
      }
      assert(p.highlight <= p.count, '共享数不能大于总数', 'PARAM_RANGE');
    } else if (n.type === 'core.matrix') {
      keys(p, 'rows columns layers');
      assert(
        int(p.rows, 1, 16) && int(p.columns, 1, 16) && int(p.layers, 1, 8),
        '行列为 1–16，层数为 1–8',
        'PARAM_RANGE',
      );
    } else if (n.type === 'core.block' || n.type === 'core.operator') {
      keys(p, n.type === 'core.block' ? 'title inputs outputs' : 'title kind inputCount');
      if (n.type === 'core.operator')
        assert(int(p.inputCount, 1, 8) && ['concat', 'add', 'multiply'].includes(p.kind), '运算节点参数无效');
      assert(str(p.title, 80) && p.title.length, '请输入模块标题');
      for (const a of [p.inputs, p.outputs])
        if (a !== undefined) assert(array(a) && a.length <= 8 && a.every(id), '端口名称无效');
      const names = ports(n).map((q) => q.id);
      assert(new Set(names).size === names.length, '端口名称不能重复');
    } else if (n.type === 'core.text' || n.type === 'core.math') {
      keys(p, 'text');
      assert(str(p.text, 160) && p.text.trim(), '请输入 1–160 字的单行文字');
    } else if (n.type.startsWith('core.lib-')) {
      keys(p, 'title');
      assert(ShapeLibrary.get(n.type) && str(p.title, 160) && !/[\x00-\x1F]/.test(p.title), '图形或标签无效');
    } else if (['core.shape', 'core.ellipse'].includes(n.type)) {
      keys(p, 'shape');
      assert(['rect', 'ellipse'].includes(p.shape), '形状无效');
    } else if (item?.kind === 'illustration') {
      keys(p, '');
    } else if (!item && n.snapshot) {
      keys(p, 'count highlight');
    } else fail('PLUGIN_MISSING', '未找到对应的组件');
  }
  function validateParts(parts) {
    assert(array(parts) && parts.length > 0 && parts.length <= 2000, '快照数量异常');
    for (const p of parts) {
      keys(p, 'kind x y w h r d fill stroke sw');
      assert(['rect', 'path', 'ellipse'].includes(p.kind), '快照包含不支持的图形');
      for (const c of [p.fill, p.stroke]) assert(c === undefined || c === 'none' || color(c), '快照颜色无效');
      assert(num(p.sw ?? 0, 0, 20), '快照线宽无效');
      if (p.kind === 'path') assert(str(p.d, 16384) && /^M[MLHVZ\d., \-+eE]+$/.test(p.d), '快照路径无效');
      else
        assert(
          [p.x, p.y, p.w, p.h, p.r || 0].every((q) => num(q)),
          '快照尺寸无效',
        );
    }
  }
  function validateSnapshot(s) {
    keys(s, 'digest author license rights ports parts');
    assert(
      /^[a-f0-9]{64}$/.test(s.digest) &&
        s.rights?.snapshot === true &&
        s.rights.shareSnapshot === true &&
        s.rights.export === true,
      '快照缺少授权或版本记录',
    );
    assert(
      array(s.ports) &&
        s.ports.length <= 32 &&
        s.ports.every(
          (p) =>
            id(p.id) &&
            ['in', 'out', 'both'].includes(p.direction) &&
            point(p.at) &&
            p.at.every((v) => v <= 1),
        ),
      '快照端口无效',
    );
    validateParts(s.parts);
  }
  function stripParts(n, recipe) {
    const { count, highlight } = n.params,
      { w, h } = n.frameMm,
      slot = w / count,
      gap = slot * (recipe?.gapRatio ?? 0.1);
    return Array.from({ length: count }, (_, i) => ({
      kind: 'rect',
      x: round(i * slot + gap / 2),
      y: 0,
      w: round(slot - gap),
      h,
      fill: (recipe?.accentEnd === 'left' ? i < highlight : i >= count - highlight)
        ? n.overrides.accent || blue
        : n.overrides.fill || pale,
    }));
  }
  function refresh(n, item) {
    validateParams(n, item);
    if (item.definition) {
      const { digest, author, license, rights, ports, definition } = item;
      const parts = item.kind === 'illustration' ? definition.parts : stripParts(n, definition.recipe);
      n.snapshot = { digest, author, license, rights, ports, parts: clone(parts) };
      validateSnapshot(n.snapshot);
      n.snapshotRef = 'snapshots/' + n.id + '.json';
    }
  }
  function makeNode(item, at, params, key, boardId) {
    assert(item && item.kind !== 'template', '缺少组件', 'PLUGIN_MISSING');
    const [w, h] = item.sizeMm;
    const n = {
      id: key,
      boardId,
      parentId: null,
      type: item.type,
      name: item.label,
      frameMm: { x: round(at[0]), y: round(at[1]), w, h },
      params: { ...item.defaults, ...params },
      rotationDeg: 0,
      locks: { position: false, params: false, style: false },
      styleRef: 'paper',
      overrides: {},
    };
    refresh(n, item);
    return n;
  }
  // A small, deliberately bounded TeX subset. Fractions and scripts remain vector objects.
  function formula(source, x, y, size, fill) {
    const symbols = {
      alpha: 'α',
      beta: 'β',
      gamma: 'γ',
      theta: 'θ',
      mu: 'μ',
      sigma: 'σ',
      Sigma: 'Σ',
      Delta: 'Δ',
      pi: 'π',
      lambda: 'λ',
      sum: '∑',
      times: '×',
      cdot: '·',
      pm: '±',
      le: '≤',
      ge: '≥',
      infty: '∞',
      rightarrow: '→',
    };
    let i = 0;
    function group(s, depth = 0, single = false) {
      assert(depth < 7, '公式嵌套过深', 'MATH_SYNTAX');
      let width = 0,
        parts = [],
        close = !single && depth > 0;
      const sub = (scale) => {
        assert(i < source.length, '公式缺少参数', 'MATH_SYNTAX');
        const b = source[i] === '{';
        if (b) i++;
        return group(scale, depth + 1, !b);
      };
      const add = (g, dx, dy) => parts.push(...g.parts.map((q) => ({ ...q, x: q.x + dx, y: q.y + dy })));
      while (i < source.length && source[i] !== '}') {
        let c = source[i++];
        if (c === '^' || c === '_') {
          const a = sub(s * 0.68);
          add(a, width, c === '^' ? -s * 0.49 : s * 0.31);
          let w = a.width;
          if (source[i] === (c === '^' ? '_' : '^')) {
            i++;
            const b = sub(s * 0.68);
            add(b, width, c === '^' ? s * 0.31 : -s * 0.49);
            w = Math.max(w, b.width);
          }
          width += w;
        } else if (c === '{') {
          const a = group(s, depth + 1);
          add(a, width, 0);
          width += a.width;
        } else {
          if (c === '\\') {
            const cmd = /^[a-zA-Z]+/.exec(source.slice(i))?.[0] || '';
            i += cmd.length;
            if (cmd === 'frac') {
              const a = sub(s * 0.78),
                b = sub(s * 0.78),
                w = Math.max(a.width, b.width) + s * 0.38;
              add(a, width + (w - a.width) / 2, -s * 0.53);
              add(b, width + (w - b.width) / 2, s * 0.59);
              parts.push({ kind: 'rect', x: width, y: -s * 0.28, w, h: s * 0.05, fill });
              width += w + s * 0.13;
              if (single) break;
              continue;
            }
            assert(Object.hasOwn(symbols, cmd), '暂不支持该公式命令 ' + cmd, 'MATH_SYNTAX');
            c = symbols[cmd];
          }
          if (c === '-') c = '−';
          parts.push({
            kind: 'text',
            x: width,
            y: 0,
            text: c,
            size: s,
            italic: /[a-zA-Z]/.test(c),
            fill,
            anchor: 'start',
          });
          width += s * (/[il., ]/.test(c) ? 0.31 : /[MW∑]/.test(c) ? 0.99 : c.charCodeAt(0) > 255 ? 1 : 0.63);
        }
        if (single) break;
      }
      if (close) assert(source[i++] === '}', '公式括号不匹配', 'MATH_SYNTAX');
      assert(parts.length && parts.length < 400, '公式为空或过长', 'MATH_SYNTAX');
      return { parts, width };
    }
    const g = group(size);
    assert(i === source.length, '公式括号不匹配', 'MATH_SYNTAX');
    return g.parts.map((p) => ({ ...p, x: round(x + p.x - g.width / 2), y: round(y + p.y) }));
  }
  function translate(p, x, y) {
    if (p.kind !== 'path') return { ...p, x: round(p.x + x), y: round(p.y + y) };
    let k = 0;
    const d = p.d.replace(/[MLHVZ]|[-+]?(?:\d*\.)?\d+(?:[eE][+-]?\d+)?/g, (a) => {
      if (/[MLHVZ]/.test(a)) {
        k = a === 'V' ? 3 : a === 'H' ? 2 : 0;
        return a;
      }
      const z = round(+a + (k % 2 ? y : x));
      if (k < 2) k = 1 - k;
      return String(z);
    });
    return { ...p, d };
  }
  function nodeParts(n) {
    if (n.type.startsWith('core.lib-')) return ShapeLibrary.parts(n);
    const a = [],
      { x, y, w, h } = n.frameMm,
      p = n.params,
      s = n.overrides,
      accent = s.accent || blue,
      fg = s.ink || ink;
    const size = (s.size || 8) * pt;
    const text = (x, y, t, z = size, fill = fg, weight = 400, anchor = 'middle') =>
      a.push({ kind: 'text', x, y, text: t, size: z, weight, anchor, fill });
    const path = (d, stroke = fg, sw = 0.26) => a.push({ kind: 'path', d, stroke, sw, fill: 'none' });
    const rect = (x, y, w, h, fill, stroke = 'none', sw = 0.25, r = 0) =>
      a.push({ kind: 'rect', x, y, w, h, fill, stroke, sw, r });
    if (n.snapshot) a.push(...n.snapshot.parts);
    else
      switch (n.type) {
        case 'core.strip': {
          a.push(...stripParts(n));
          const b = (w * (p.count - p.highlight)) / p.count;
          if (p.highlight > 0) {
            path('M ' + b + ' -2 V -4 H ' + w + ' V -2', accent);
            text((w + b) / 2, -6, '最近 ' + p.highlight + ' 项', size, accent, 600);
          }
          if (b > 0) text(b / 2, -6, '较早 ' + (p.count - p.highlight) + ' 项', size, gray, 500);
          path('M 0 ' + (h + 2) + ' V ' + (h + 4) + ' H ' + w + ' V ' + (h + 2), gray);
          text(w / 2, h + 9, '目标段长  N = ' + p.count, size, fg, 500);
          const den = p.count;
          a.push(...formula('S_{1} / ' + den + '   +   S_{2} / ' + den, w / 2, h + 18, size * 1.16, fg));
          break;
        }
        case 'core.matrix': {
          const offset = Math.min(w, h) * 0.075,
            d = (p.layers - 1) * offset;
          for (let i = p.layers - 1; i >= 0; i--)
            rect(
              i * offset,
              d - i * offset,
              w - d,
              h - d,
              i ? (i % 2 ? '#D6E4F5' : '#E8F0FB') : '#F7FAFF',
              accent,
              0.32,
            );
          for (let i = 1; i < p.columns; i++)
            path('M ' + (i * (w - d)) / p.columns + ' ' + d + ' V ' + h, accent, 0.17);
          for (let i = 1; i < p.rows; i++)
            path('M 0 ' + (d + (i * (h - d)) / p.rows) + ' H ' + (w - d), accent, 0.17);
          break;
        }
        case 'core.block':
          rect(0, 0, w, h, s.fill || '#E6EFFB', accent, 0.3, 0.9);
          text(w / 2, h / 2 + size * 0.35, p.title, size, fg, 500);
          break;
        case 'core.operator':
          a.push({ kind: 'ellipse', x: 0, y: 0, w, h, fill: s.fill || '#ECF5F2', stroke: accent, sw: 0.32 });
          text(w / 2, h / 2 + size * 0.35, p.title, size, fg, 500);
          break;
        case 'core.text':
          text(w / 2, h / 2 + size * 0.35, p.text, size, fg, s.weight || 400);
          break;
        case 'core.math':
          a.push(...formula(p.text, w / 2, h / 2 + size * 0.3, size, fg));
          break;
        default:
          a.push({ kind: p.shape, x: 0, y: 0, w, h, fill: s.fill || '#EDF3FA', stroke: accent, sw: 0.32 });
      }
    return a.map((v) => ({ ...translate(v, x, y), id: n.id }));
  }
  const inside = (p, b) => p[0] > b.x && p[0] < b.x + b.w && p[1] > b.y && p[1] < b.y + b.h;
  function hits(a, b, r) {
    return a[1] === b[1]
      ? a[1] > r.y && a[1] < r.y + r.h && Math.min(a[0], b[0]) < r.x + r.w && Math.max(a[0], b[0]) > r.x
      : a[0] > r.x && a[0] < r.x + r.w && Math.min(a[1], b[1]) < r.y + r.h && Math.max(a[1], b[1]) > r.y;
  }
  function route(d, e) {
    const node = (k) => d.nodes.find((n) => n.id === k);
    const f = node(e.from[0]),
      t = node(e.to[0]),
      b = d.boards[0];
    assert(f && t && f !== t, '连线端点不存在或自连', 'INVALID_PORT');
    const start = endpoint(f, e.from[1], 'out'),
      end = endpoint(t, e.to[1], 'in');
    const obs = d.nodes.filter((n) => n !== f && n !== t).map((n) => n.frameMm);
    const points = [start, ...e.points, end],
      out = [start];
    const free = (p) =>
      p.every(
        ([x, y], j) =>
          num(x, 0, b.widthMm) && num(y, 0, b.heightMm) && (!j || !obs.some((r) => hits(p[j - 1], p[j], r))),
      );
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1],
        z = points[i],
        [x, y] = a,
        [u, v] = z,
        mid = round((x + u) / 2);
      const candidates = [
        [a, [mid, y], [mid, v], z],
        [a, [u, y], z],
        [a, [x, v], z],
      ];
      if (x === u || y === v) candidates.unshift([a, z]);
      const lane = (j) => [a, [x, j], [u, j], z];
      if (u < x && i === 1 && points.length === 2) {
        const by = Math.max(f.frameMm.y + f.frameMm.h, t.frameMm.y + t.frameMm.h) + 4;
        candidates.unshift([a, [x + 3, y], [x + 3, by], [u - 3, by], [u - 3, v], z]);
      }
      let choice = candidates.find(free);
      if (!choice)
        for (const r of obs.slice(0, 64)) {
          choice = [lane(r.y - 2), lane(r.y + r.h + 2)].find(free);
          if (choice) break;
        }
      if (!choice)
        fail('LAYOUT_BLOCKED', '连线路径被挡住，请移动障碍、调整折点或增加画板空间', { objectId: e.id });
      for (const p of choice.slice(1)) if (out.at(-1)[0] !== p[0] || out.at(-1)[1] !== p[1]) out.push(p);
    }
    assert(out.length > 1, '端点重合', 'LAYOUT_BLOCKED');
    return out;
  }
  function edgeParts(d, e) {
    const pts = route(d, e),
      [x, y] = pts.at(-1),
      [u, v] = pts.at(-2),
      dx = Math.sign(x - u),
      dy = Math.sign(y - v),
      fill = e.color || ink;
    return [
      {
        kind: 'path',
        d: 'M ' + pts.map((p) => p.join(' ')).join(' L '),
        stroke: fill,
        sw: 0.36,
        fill: 'none',
        id: e.id,
      },
      {
        kind: 'path',
        d:
          'M ' +
          x +
          ' ' +
          y +
          ' L ' +
          (x - 2 * dx + dy) +
          ' ' +
          (y - 2 * dy - dx) +
          ' L ' +
          (x - 2 * dx - dy) +
          ' ' +
          (y - 2 * dy + dx) +
          ' Z',
        fill,
        id: e.id,
      },
    ];
  }
  function scene(d) {
    const b = d.boards[0],
      parts = d.edges.flatMap((e) => edgeParts(d, e)),
      nodes = new Map(d.nodes.map((n) => [n.id, n]));
    for (const k of d.order) {
      parts.push(...nodeParts(nodes.get(k)));
      assert(parts.length <= 50000, '图形数量超出限制');
    }
    return { width: b.widthMm, height: b.heightMm, parts };
  }
  return {
    blue,
    ink,
    pale,
    pt,
    round,
    clone,
    fail,
    assert,
    array,
    obj,
    str,
    id,
    num,
    point,
    color,
    keys,
    catalog,
    ports,
    endpoint,
    validateParams,
    validateSnapshot,
    makeNode,
    refresh,
    nodeParts,
    scene,
    route,
    edgeParts,
    inside,
  };
})();
