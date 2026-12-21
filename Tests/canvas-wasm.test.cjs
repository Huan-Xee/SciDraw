'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { call } = require('./canvas-runtime.cjs');
const { board, block, node, drawing, linkedBoard } = require('./canvas-fixture.cjs');

test('组合拖动逐轴应用智能与网格吸附，临时关闭后仍从原图计算', () => {
  const doc = drawing();
  const gesture = { mode: 'move', ids: ['left', 'right'], raw: { dx: 5.2, dy: 22.5 } };
  const snapped = call('gesture.drag', doc, gesture, 4, true, 5);
  assert.deepEqual(snapped.ops, [{ op: 'node.move', id: 'left', atMm: [10, 31] }]);
  assert.deepEqual(snapped.gridAxes, ['x']);
  assert.deepEqual(snapped.guides.map(g => [g.axis, g.at]), [['y', 37]]);
  assert.deepEqual(snapped.doc.nodes[1], doc.nodes[1]);
  assert.match(call('overlay.guides', snapped.guides, 4, board), /id="snap-guides"/);
  assert.match(call('overlay.grid', snapped.gridAxes, 4, ...snapped.point), /translate\(10 31\) scale\(0\.25\)/);

  const free = call('gesture.drag', doc, gesture, 4, false, 0);
  assert.deepEqual(free.point, [10.2, 31.5]);
  assert.deepEqual(free.guides, []);
  assert.deepEqual(doc, drawing());
});

test('缩放四角时对角点固定，预览与提交的移位、尺寸一致', () => {
  const doc = drawing();
  for (const [corner, point, frame] of [
    ['00', [10, 15], { x: 10, y: 15, w: 20, h: 6 }],
    ['01', [10, 25], { x: 10, y: 9, w: 20, h: 16 }],
    ['10', [35, 15], { x: 5, y: 15, w: 30, h: 6 }],
    ['11', [35, 25], { x: 5, y: 9, w: 30, h: 16 }],
  ]) {
    const t = { mode: 'resize', key: 'left', corner, raw: { dx: 4, dy: 5 } };
    const result = call('gesture.drag', doc, t, 4, false, 5);
    assert.deepEqual(result.point, point);
    assert.deepEqual(result.doc.nodes[0].frameMm, frame);
    assert.deepEqual(result.ops, [
      { op: 'node.move', id: 'left', atMm: [frame.x, frame.y] },
      { op: 'node.resize', id: 'left', patch: { w: frame.w, h: frame.h } },
    ]);
  }
  const crossed = { mode: 'resize', key: 'left', corner: '00', raw: { dx: 25, dy: 0 } };
  assert.equal(call('gesture.drag', doc, crossed, 4, false, 0), null);
});

test('拖动已有折点、追加折点与无效索引在同一 WASM 实例中互不污染', () => {
  const doc = drawing();
  const t = { mode: 'edge', key: 'link', raw: { end: [42.125, 23] } };
  const drag = (point, step) => call('gesture.drag', doc, { ...t, point }, 4, false, step);
  for (const index of ['0', 0]) {
    const moved = drag(index, 5);
    assert.deepEqual(moved.doc.edges[0].points, [[40, 25]]);
    assert.deepEqual(moved.ops, [{ op: 'edge.setWaypoints', id: 'link', points: [[40, 25]] }]);
    assert.match(call('art.draw', moved.doc, ['link'], 4, false, null).markup,
      /data-point="0" cx="40" cy="25"/);
  }
  assert.throws(() => drag('7', 5), { code: 'INVALID_INPUT' });
  assert.deepEqual(drag(undefined, 0).ops[0].points, [[50, 18], [42.125, 23]]);
  assert.deepEqual(call('gesture.bend', doc, doc.edges[0])[0].points, [[50, 18], [65, 41]]);
});

test('单次预览只返回绘图和提交信息，与先拖动再绘图的结果一致', () => {
  const doc = drawing();
  for (const [gesture, selected, smart, step] of [
    [{ mode: 'move', ids: ['left', 'right'], raw: { dx: 5.2, dy: 22.5 } }, ['left', 'right'], true, 5],
    [{ mode: 'move', ids: ['left'], raw: { dx: 5.2, dy: 22.5 } }, [], false, 0],
    [{ mode: 'resize', key: 'left', corner: '01', raw: { dx: 4, dy: 5 } }, ['left'], false, 5],
    [{ mode: 'edge', key: 'link', point: '0', raw: { end: [42.125, 23] } }, ['link'], false, 5],
    [{ mode: 'edge', key: 'link', raw: { end: [42.125, 23] } }, ['link'], false, 0],
  ]) {
    const { doc: moved, ...feedback } = call('gesture.drag', doc, gesture, 4, smart, step);
    const artwork = call('art.draw', moved, selected, 4, false, null);
    const preview = call('gesture.preview', doc, gesture, 4, smart, step, selected, false, null);
    assert.deepEqual(preview, { ...feedback, artwork });
    assert.ok(!Object.hasOwn(preview, 'doc'));
  }
  const crossed = { mode: 'resize', key: 'left', corner: '00', raw: { dx: 25, dy: 0 } };
  assert.equal(call('gesture.preview', doc, crossed, 4, false, 0, ['left'], false, null), null);
  assert.deepEqual(doc, drawing());
});

test('拖动遮挡连线路径时保留待校验的操作，移开后预览可恢复', () => {
  const doc = drawing();
  doc.nodes.push(node('obstacle', [5, 42]));
  doc.order.push('obstacle');
  const drag = { mode: 'move', ids: ['obstacle'], raw: { dx: 38, dy: -30 } };
  const preview = () => call('gesture.preview', doc, drag, 4, false, 0, drag.ids, false, null);
  const blocked = preview();
  assert.equal(blocked.artwork, null);
  assert.deepEqual(blocked.ops, [{ op: 'node.move', id: 'obstacle', atMm: [43, 12] }]);
  drag.raw = { dx: 1, dy: 0 };
  assert.match(preview().artwork.markup, /data-id="obstacle"/);
});

// Compare each incremental frame against the stateless full rendering path.
function dragFrames(doc, t, selected, painted = selected) {
  let first = true;
  let connector = call('art.draw', doc, painted, 4, false, null).markup.match(/<g data-connector="link">(.*?)<\/g>/)?.[1];
  return (raw, smart = false, step = 0) => {
    const args = [{ ...t, raw }, 4, smart, step, selected, false, null];
    const frame = call('gesture.patch', first ? doc : null, ...args, first ? painted : null);
    first = false;
    const full = call('gesture.preview', doc, ...args);
    if (!full?.artwork) {
      assert.deepEqual(frame, full);
      return frame;
    }
    const { artwork: { markup, bounds }, ...feedback } = full;
    const { artwork, ...result } = frame;
    assert.deepEqual(result, feedback);
    assert.deepEqual(artwork.bounds, bounds);
    assert.equal(artwork.handles, markup.match(/<g data-grips="">(.*)<\/g><\/g>$/)[1]);
    const path = markup.match(/<g data-connector="link">(.*?)<\/g>/)?.[1];
    assert.deepEqual(artwork.edges, path === connector ? [] : [['link', path]]);
    connector = path;
    for (const [id, nodeSvg] of artwork.resized)
      assert.equal(nodeSvg, markup.match(new RegExp(`<g data-id="${id}"[^>]+>(.*?)</g>`))[1]);
    return frame;
  };
}

test('增量平移以原画板为基准，切换吸附时保留锁定、选框和连线状态', () => {
  const doc = drawing();
  const t = { mode: 'move', ids: ['left', 'right'] };
  const frame = dragFrames(doc, t, t.ids, ['link']);
  const delta = { dx: 5.2, dy: 22.5 };
  assert.deepEqual(frame(delta, true, 5).artwork.moved, [['left', 5, 22]]);
  assert.deepEqual(frame(delta).point, [10.2, 31.5]);
  assert.deepEqual(frame({ dx: 0, dy: 0 }).artwork.moved, [['left', 0, 0]]);
  assert.throws(() => call('gesture.patch', null, { ...t, ids: ['right'], raw: delta }, 4, false, 0, t.ids),
    { code: 'INVALID_INPUT' });
  call('gesture.finish');
  assert.throws(() => frame(delta), { code: 'INVALID_INPUT' });
});

test('参考线与图元等距时优先，未吸附的轴才对齐网格，Option 释放后可恢复', () => {
  const doc = drawing();
  doc.guides = [{ axis: 'x', mm: 11.25 }, { axis: 'y', mm: 30.5 }];
  const t = { mode: 'move', ids: ['left'] };
  const frame = dragFrames(doc, t, t.ids);
  // The other node starts at y=31. Its edge and the guide are both 0.25 mm away.
  const delta = { dx: 5.2, dy: 21.75 };
  const snapped = frame(delta, true, 5);
  assert.deepEqual(snapped.point, [11.25, 30.5]);
  assert.deepEqual(snapped.guides.map(g => [g.axis, g.at, g.reference, g.lo, g.hi]),
    [['x', 11.25, true, 0, 60], ['y', 30.5, true, 0, 100]]);
  assert.deepEqual(frame(delta, false, 5).point, [10, 30]);
  const option = frame(delta, false, 0);
  assert.deepEqual(option.point, [10.2, 30.75]);
  assert.deepEqual(option.guides, []);
  const mixed = frame({ dx: 5.2, dy: 3.2 }, true, 5);
  assert.deepEqual(mixed.point, [11.25, 10]);
  assert.deepEqual(mixed.gridAxes, ['y']);
  assert.deepEqual(frame(delta, true, 5).point, snapped.point);
  call('gesture.finish');
});

test('插入图元的两边及中线均能对齐标尺参考线，吸附阈值随缩放变化', () => {
  const doc = { boards: [board], nodes: [], guides: [{ axis: 'x', mm: 33 }] };
  const insert = (x, unit = 4, drawing = doc) =>
    call('alignment.insert', drawing, { x, y: 10, w: 12, h: 8 }, unit, true, 0);
  for (const x of [32, 26, 20]) {
    const placed = insert(x);
    assert.equal(placed.x, x + 1);
    assert.equal(placed.guides[0].reference, true);
    assert.equal(insert(x, 12).x, x);
    assert.equal(insert(x, 4, { ...doc, guides: [] }).x, x);
  }
});

test('增量预览仅更新变形图元和受影响的路径，折点和尺寸不会逐帧累加', () => {
  const doc = drawing();
  const resize = dragFrames(doc, { mode: 'resize', key: 'left', corner: '00' }, ['left']);
  assert.equal(resize({ dx: 25, dy: 0 }), null);
  const changed = resize({ dx: 4, dy: 5 }, false, 5);
  assert.deepEqual(changed.artwork.resized.map(([id]) => id), ['left']);
  assert.deepEqual(changed.artwork.moved, []);
  assert.deepEqual(resize({ dx: 4.1, dy: 5.2 }, false, 5).artwork.resized, []);
  assert.equal(resize({ dx: 0, dy: 0 }).artwork.resized.length, 1);
  for (const point of ['0', undefined]) {
    const bend = dragFrames(doc, { mode: 'edge', key: 'link', point }, ['link'], ['left']);
    bend({ end: [42.125, 23] }, false, 5);
    const next = bend({ end: [45, 22] });
    assert.deepEqual(next.artwork.resized, []);
    assert.deepEqual(next.artwork.moved, []);
    assert.equal(next.ops[0].points.length, point ? 1 : 2);
  }
  call('gesture.finish');
});

test('增量移动障碍物保持非相邻边的绕行和恢复，受阻帧不会覆盖上次成功的路径', () => {
  const doc = drawing();
  doc.nodes.push(node('obstacle', [5, 42]));
  doc.order.push('obstacle');
  const t = { mode: 'move', ids: ['obstacle'] };
  const frame = dragFrames(doc, t, t.ids);
  assert.equal(frame({ dx: 38, dy: -30 }).artwork, null);
  assert.deepEqual(frame({ dx: 1, dy: 0 }).artwork.edges, []);
  doc.edges[0].points = [];
  const reroute = dragFrames(doc, t, t.ids);
  assert.equal(reroute({ dx: 35, dy: -22 }).artwork.edges.length, 1);
  assert.deepEqual(reroute({ dx: 35, dy: -22 }).artwork.edges, []);
  assert.equal(reroute({ dx: 0, dy: 0 }).artwork.edges.length, 1);
  call('gesture.finish');
});

test('批量计算的连线、箭头和点击路径与导出一致，精确保留小数折点与障碍物顺序', () => {
  const doc = drawing();
  doc.nodes.splice(1, 0, node('middle', [41, 20]));
  doc.order.push('middle');
  doc.edges[0].points = [[50.125, 18.875]];
  doc.edges.push({ id: 'link2', from: ['middle', 'out'], to: ['right', 'in'], points: [] });
  for (const reverse of [false, true]) {
    if (reverse) doc.nodes.reverse();
    const { markup } = call('art.draw', doc, [], 4, false, null);
    const candidate = call('art.candidate', doc);
    assert.match(markup, /L 50\.125 18\.875/);
    for (const e of doc.edges) {
      const [line, arrow] = call('edgeParts', doc, e);
      const group = markup.match(new RegExp(`<g data-connector="${e.id}">(.*?)</g>`))[1];
      assert.deepEqual([...group.matchAll(/ d="([^"]+)"/g)].map(m => m[1]), [line.d, arrow.d, line.d]);
      assert.ok(candidate.includes(line.d) && candidate.includes(arrow.d));
    }
  }
});

test('300 个图元和 285 条边只更新一个图元、一条边和选框，输出不足整帧的 5%', () => {
  const doc = linkedBoard();
  assert.deepEqual([doc.nodes.length, doc.edges.length], [300, 285]);
  const t = { mode: 'move', ids: ['n0'], raw: { dx: 1, dy: 2 } };
  const args = [t, 4, false, 0, t.ids, false, null];
  call('gesture.patch', doc, ...args);
  t.raw.dx = 3;
  const frame = call('gesture.patch', null, ...args);
  const full = call('gesture.preview', doc, ...args);
  const bytes = data => Buffer.byteLength(JSON.stringify(data));
  assert.deepEqual(frame.artwork.moved, [['n0', 3, 2]]);
  assert.deepEqual(frame.artwork.resized, []);
  assert.deepEqual(frame.artwork.edges.map(([id]) => id), ['e0']);
  assert.ok(bytes(frame) < bytes(full) / 20);
  call('gesture.finish');
});

test('向右框选要求完全包围，反向框选接受交叠，锁定图元仍可选中', () => {
  const doc = drawing();
  const a = [5, 9], b = [75, 40];
  const forward = call('gesture.marquee', doc, a, b, 70, 31);
  const backward = call('gesture.marquee', doc, b, a, -70, -31);
  assert.deepEqual(forward.ids, ['left']);
  assert.deepEqual(backward.ids, ['left', 'right']);
  for (const box of [forward, backward]) {
    assert.deepEqual([box.x, box.y, box.width, box.height], [5, 9, 70, 31]);
    assert.match(call('overlay.box', box, 4), /stroke-width="0.25"/);
  }
});

test('连续点击插入先居中、再换位置，拖放到边界仍留在画板内', () => {
  const doc = { boards: [board], nodes: [] };
  for (const [i, expected] of [[37.5, 24], [5, 5], [33, 5]].entries()) {
    const at = call('gesture.insert', doc, block);
    assert.deepEqual(at, expected);
    doc.nodes.push(node('n' + i, at));
  }
  const tile = call('gesture.tile', doc, block, [], [99, 0], 4, false, 5);
  assert.deepEqual(tile.atMm, [75, 0]);
  assert.match(call('overlay.placement', tile, 4), /x="75" y="0" width="25" height="12"/);
});

test('插件模板展开自引用组件，落点扣除模板自身的非零起点', () => {
  const template = {
    kind: 'template', type: 'paper@1.0.0/pair',
    definition: { nodes: [
      { type: 'self:unit', atMm: [3, 4] },
      { type: 'self:unit', atMm: [38, 14] },
    ] },
  };
  const place = catalog => call('gesture.tile', drawing(), template, catalog, [50, 30], 4, false, 0);
  assert.throws(() => place([]), { code: 'INVALID_INPUT' });
  const tile = place([{ ...block, type: 'paper@1.0.0/unit' }]);
  assert.deepEqual([tile.x, tile.y, tile.w, tile.h], [20, 19, 60, 22]);
  assert.deepEqual(tile.atMm, [17, 15]);
});

test('复制保留尺寸、名称、样式与锁定状态，只重连两端都选中的边', () => {
  const { nodes, edges } = drawing();
  nodes[0].overrides = { fill: '#123456' };
  nodes[0].name = '定制名称';
  const ops = call('gesture.duplicate', [...nodes, ...edges], edges);
  assert.deepEqual(ops.slice(0, 2), nodes.map((n, i) => ({
    op: 'node.create', type: n.type, params: n.params, bind: '$copy' + i,
    atMm: i === 0 ? [8, 12] : [73, 34],
  })));
  assert.deepEqual(ops.filter(op => op.id === '$copy0'), [
    { op: 'node.resize', id: '$copy0', patch: { w: 25, h: 12 } },
    { op: 'style.patch', id: '$copy0', patch: nodes[0].overrides },
    { op: 'node.rename', id: '$copy0', name: nodes[0].name },
    { op: 'lock.patch', id: '$copy0', patch: nodes[0].locks },
  ]);
  assert.deepEqual(ops.find(op => op.id === '$copy1' && op.op === 'lock.patch').patch, nodes[1].locks);
  assert.deepEqual(ops.filter(op => op.op === 'edge.connect'), [
    { op: 'edge.connect', from: ['$copy0', 'out'], to: ['$copy1', 'in'] },
  ]);
  assert.ok(!call('gesture.duplicate', [nodes[0]], edges).some(op => op.op === 'edge.connect'));
});

test('方向键细移与 Shift 步进跳过锁定图元，按首个图元对齐时忽略连线', () => {
  const doc = drawing();
  const ids = doc.order;
  assert.deepEqual(call('gesture.nudge', doc, ids, 'ArrowLeft', false),
    [{ op: 'node.move', id: 'left', atMm: [4.9, 9] }]);
  assert.deepEqual(call('gesture.nudge', doc, ids, 'ArrowDown', true),
    [{ op: 'node.move', id: 'left', atMm: [5, 10] }]);
  const selected = [...doc.edges, ...doc.nodes.toReversed()];
  assert.deepEqual(call('gesture.align', selected, 'alignX'),
    [{ op: 'node.move', id: 'left', atMm: [70, 9] }]);
});

test('以指针缩放时画板坐标固定，缩放上下限和实际尺寸可恢复', () => {
  const point = (unit, pan) => {
    const view = call('view.position', board, unit, 800, 600, 24, pan);
    return call('view.pointer', 337, 290, 35 + view.left, 20 + view.top, unit);
  };
  const pan = [10, -8];
  assert.deepEqual(point(4, pan), [20, 20]);
  const zoomed = call('view.zoom', 4, 8, pan, 337, 290, 24, 35, 20, 800, 600);
  assert.deepEqual(zoomed, [8, [130, 32]]);
  assert.deepEqual(point(...zoomed), [20, 20]);
  assert.equal(call('view.zoom', 45, 'plus', pan)[0], 45);
  assert.equal(call('view.zoom', 0.1, 'minus', pan)[0], 0.1);
  assert.equal(call('view.percent', call('view.zoom', 4, 'actual', pan)[0]), 100);
});

test('水平与垂直标尺使用毫米刻度，画板外标记变淡，网格根据缩放合并', () => {
  for (const horizontal of [true, false]) {
    const ticks = call('view.ticks', horizontal, 50, 200, 20, 5);
    assert.deepEqual([...ticks.matchAll(/data-mm="(-?\d+)" opacity="([\d.]+)"/g)]
      .map(m => [Number(m[1]), Number(m[2])]), [[-10, 0.55], [0, 1], [10, 1], [20, 1], [30, 0.55]]);
    assert.match(ticks, horizontal ? /x="50" y="11" data-mm="0"/ : /translate\(11 50\) rotate\(-90\)/);
  }
  assert.match(call('view.grid', board, 1, 0.5), /M4\.000 0V60M8\.000 0V60/);
  assert.throws(() => call('view.grid', board, 1, 0), { code: 'INVALID_INPUT' });
  assert.throws(() => call('view.ticks', true, 0, 200, 20, 0), { code: 'INVALID_INPUT' });
});

test('编辑画布与候选预览共用图元，预览隐藏控件并正确转义论文文本', () => {
  const doc = drawing();
  doc.nodes[0].name = 'A & "B"';
  const draw = call('art.draw', doc, ['left', 'right', 'link'], 4, false, null);
  assert.deepEqual([draw.width, draw.height], [100, 60]);
  assert.deepEqual(draw.bounds, { x: 5, y: 9, w: 90, h: 34 });
  assert.match(draw.markup, /aria-label="A &amp; &quot;B&quot;"/);
  assert.match(draw.markup, /data-id="right" class="locked"/);
  assert.equal(draw.markup.match(/data-resize=/g).length, 4);
  const candidate = call('art.candidate', doc);
  assert.match(candidate, /viewBox="0 0 100 60"/);
  assert.doesNotMatch(candidate, /data-|class="knob"/);
  for (const svg of [draw.markup, candidate]) {
    assert.match(svg, /论文 &lt;script&gt; &amp; &quot;θ&quot;/);
    assert.doesNotMatch(svg, /<script>/);
    assert.match(svg, /M 30 15 L 40 15 L 40 18 L 50 18/);
  }
});

test('连线模式隐藏缩放手柄，起点确定后只允许目标图元的输入端口', () => {
  const { markup } = call('art.draw', drawing(), ['left'], 4, true, ['left', 'out']);
  assert.doesNotMatch(markup, /data-resize/);
  assert.equal(markup.match(/data-port=/g).length, 4);
  assert.equal(markup.match(/data-ok="true"/g).length, 1);
  assert.match(markup, /data-port="in" data-id="right" data-ok="true" cx="70" cy="37"/);
});

test('编组拖动时手工折点与两端一起移动，反向移动和归位不叠加偏移', () => {
  const doc = drawing();
  doc.nodes[1].locks.position = false;
  const ids = ['left', 'right'];
  const t = {mode: 'move', ids};
  const raw = {dx: 2, dy: 4};
  const bends = () => call('gesture.drag', doc, {...t, raw}, 4, false, 0).doc.edges[0].points;
  assert.deepEqual(bends(), [[50, 18]]);
  doc.groups = [{id: 'pair', members: ids}];
  assert.deepEqual(bends(), [[52, 22]]);
  const frame = dragFrames(doc, t, ids);
  for (const step of [raw, {dx: -1,dy: -3}, {dx: 0,dy: 0}])
    assert.equal(frame(step).artwork.edges.length, 1);
  call('gesture.finish');
});

test('拖绘按图形语义决定宽高比，可用 Shift 反转，反向绘图不会越界', () => {
  const core = call('catalog', []);
  const card = name => core.find(c=>c.type===name) || call('ShapeLibrary.get', name);
  const draw = (name, start=[10, 8], end=[43, 20], shift=false, grid=0) =>
    call('gesture.sketch', {boards:[board],nodes:[]}, card(name), start, end, 4, false, grid, shift);
  for (const name of ['core.lib-square','core.lib-circle','core.lib-rounded-square','core.operator']) {
    const result = draw(name);
    assert.deepEqual([result.w,result.h,result.locked],[33,33,true],name);
    const temp = draw(name,[68,45],[35,33],true);
    assert.deepEqual([temp.x,temp.y,temp.w,temp.h,temp.locked],[35,33,33,12,false],name);
    const corner = draw(name,[2,40],[-20,55]);
    assert.deepEqual([corner.x,corner.y,corner.w,corner.h],[0,40,2,2]);
  }
  for (const name of ['core.shape','core.ellipse','core.block','core.lib-arrow-right','core.lib-round-rect']) {
    const result = draw(name);
    assert.deepEqual([result.w,result.h,result.locked],[33,12,false],name);
    assert.equal(result.ops.length,2);
    assert.equal(result.ops[0].bind, result.ops[1].id);
    assert.deepEqual(result.ops[1].patch, { w:33,h:12 });
  }
  const square=draw('core.shape',[14,29],[37,46],true,5);
  assert.deepEqual([square.x,square.y,square.w,square.h],[15,30,20,20]);
  assert.equal(draw('core.shape',[1,1],[1,1]),null);
  assert.match(call('art.sketch',card('core.shape'),square),/id="sketch-ghost".*width="20" height="20"/);
  const symbol=card('core.lib-flask');
  const result=draw(symbol.type);
  assert.ok(Math.abs(result.w/result.h - symbol.sizeMm[0]/symbol.sizeMm[1]) < 0.001);
  const doc=drawing();
  const rect=card('core.shape');
  const guided=call('gesture.sketch',doc,rect,[6,9.2],[30,30.7],4,true,0,false);
  assert.deepEqual([guided.x,guided.y,guided.w,guided.h],[5,9,25,22]);
  assert.equal(guided.guides.length,2);
});

test('等比锁影响属性及手柄，旋转后对角锚点和端口随图形变化', () => {
  const doc=drawing(), n=doc.nodes[0];
  n.lockAspect = true;
  assert.deepEqual(call('gesture.dimension',n,'w',50),{w:50,h:24});
  const drag=(mode,dx,dy,opts={})=>call('gesture.drag',doc,{mode,key:'left',corner:'11',raw:{dx,dy},...opts},4,false,0);
  assert.deepEqual(drag('resize',25,0).doc.nodes[0].frameMm,{x:5,y:9,w:50,h:24});
  assert.deepEqual(drag('resize',25,0,{shift:true}).doc.nodes[0].frameMm,{x:5,y:9,w:50,h:12});
  n.lockAspect = false;
  n.rotationDeg = 90;
  assert.deepEqual(drag('resize',0,4).doc.nodes[0].frameMm,{x:3,y:11,w:29,h:12});
  assert.deepEqual(drag('resize',-2,1,{corner:'m1'}).doc.nodes[0].frameMm,{x:4,y:8,w:25,h:14});
  assert.deepEqual(call('endpoint',n,'out','out'),[17.5,27.5]);
  n.rotationDeg = 0;
  const turn=drag('rotate',10,10,{start:[17.5,5],shift:true});
  assert.deepEqual(turn.ops,[{op:'node.transform',id:'left',patch:{rotationDeg:90}}]);
  assert.equal(turn.doc.nodes[0].rotationDeg,90);
  n.locks.position=true;
  assert.equal(drag('rotate',10,10,{start:[17.5,5]}),null);
});
