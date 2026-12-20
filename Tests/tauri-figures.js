// Real WebKit controls, disposable workspace, no access to the user's documents.
(async () => {
  const q = (s) => document.querySelector(s);
  const state = () => window.snapshot;
  const doc = () => state().doc;
  const signal = (stage) => window.post('__qa', { stage });
  const delay = (n) => new Promise((resolve) => setTimeout(resolve, n));
  const check = (value, message) => {
    if (!value) throw new Error(message);
  };
  async function wait(test, name) {
    for (let i = 0; i < 1000; i++) {
      if (test()) return;
      await delay(25);
    }
    throw new Error(
      name +
        ' / ' +
        state()?.doc.revision +
        ' / ' +
        (q('#problem')?.textContent || q('#toast')?.textContent || ''),
    );
  }
  function click(sel) {
    const control = q(sel);
    check(control && !control.disabled, '找不到可用控件 ' + sel);
    control.click();
  }
  const act = (key, parent = '') => click(parent + ' [data-action="' + key + '"]');
  const dialog = (key) => act(key, '#dialog');
  async function changed(name, fn) {
    const revision = doc().revision;
    fn();
    await wait(() => doc().revision === revision + 1, name);
  }
  async function capture(stage) {
    await delay(180);
    window.__scidrawCaptured = null;
    signal(stage);
    await wait(() => window.__scidrawCaptured !== null, stage);
    check(window.__scidrawCaptured, stage);
  }

  const open = (key) => {
    act('workshop', '#bar');
    dialog(key);
  };
  const ready = () => wait(() => q('#sci-apply:enabled') && q('#sci-result img')?.naturalWidth, '预览');
  const input = (sel, text) => {
    q(sel).value = text;
    q(sel).dispatchEvent(new Event('input', { bubbles: true }));
  };
  const accept = () => changed('应用', () => click('#sci-apply'));
  const undo = () => changed('撤销', () => act('undo', '#bar'));
  await wait(() => state()?.pages?.length === 1 && q('#canvas .edge'), '初始画板');
  const initial = state().activePage;
  signal('view-normal');
  await wait(() => innerWidth === 1280, '桌面宽度');

  open('recognize');
  await wait(() => q('#media-open'), '识图面板');
  click('#media-open');
  await wait(() => q('#recognize-offline:enabled') && q('#media-photo img')?.naturalWidth, '预览 PDF');
  const box = q('#media-photo');
  const bounds = box.getBoundingClientRect();
  for (const [type, x, y] of [
    ['pointerdown', 0.98, 0.96],
    ['pointermove', 0.02, 0.04],
    ['pointerup', 0.02, 0.04],
  ]) {
    box.dispatchEvent(
      new PointerEvent(type, {
        bubbles: true,
        pointerId: 22,
        button: 0,
        clientX: bounds.x + x * bounds.width,
        clientY: bounds.y + y * bounds.height,
      }),
    );
  }
  check(!q('#media-mask').hidden && Number(q('#area-0').value) < 4, '反向框选');
  click('#recognize-offline');
  await ready();
  const graph = () => JSON.parse(q('#recognize-source').value);
  check(graph().nodes.length === 3 && graph().edges.length === 2, '识图节点与连线');
  await capture('capture-recognition');
  click('[data-flip="0"]');
  await ready();
  check(graph().edges[0][0] === 'n2', '调整方向');
  click('[data-flip="0"]');
  await ready();
  input('[data-label="1"]', '数据分析');
  check(q('#sci-apply').disabled, '更改文字后禁止过期结果');
  click('#recognize-read');
  await ready();
  await accept();
  check(
    state().activePage !== initial && doc().nodes.length === 3 && doc().edges.length === 2,
    '转成可编辑画板',
  );
  check(doc().nodes[1].params.title === '数据分析', '修改文字');
  await undo();
  check(state().pages.length === 1, '撤销识图');
  await changed('重做识图', () => act('redo', '#bar'));
  const [a, b, c] = doc().nodes;
  window.post('select', { ids: [a.id, b.id, c.id, ...doc().edges.map((e) => e.id)] });
  await wait(() => state().selected.length === 5, '选择入图对象');
  window.post('bridge', { enabled: true });
  await wait(() => state().enabled, '开启桥接');
  signal('review-pair');
  await wait(() => q('[data-action="allow"]'), '授权面板');
  const mode = q('dialog .card select');
  check(mode.value === 'preview', '默认权限变化');
  mode.value = 'redraw';
  dialog('allow');
  await wait(() => state().access[0]?.mode === 'redraw', '局部重绘授权');
  const f = c.frameMm;
  const args = {
    apiVersion: 1,
    documentId: doc().documentId,
    baseRevision: doc().revision,
    requestId: 'paper-1',
    mode: 'apply',
    scope: {
      nodeIds: [a.id, b.id, c.id],
      edgeIds: doc().edges.map((e) => e.id),
      boardId: doc().boards[0].id,
      selectionVersion: state().selectionVersion,
      edgePolicy: 'incident-routes',
      allowCreate: true,
      allowDelete: true,
    },
    ops: [
      { op: 'node.setText', id: b.id, text: '统计检验' },
      { op: 'object.delete', id: c.id },
      {
        op: 'node.create',
        bind: '$new',
        type: 'core.block',
        params: { title: '验证结果' },
        atMm: [f.x, f.y],
      },
      { op: 'node.resize', id: '$new', patch: { w: f.w, h: f.h } },
      { op: 'edge.connect', from: [b.id, 'out'], to: ['$new', 'in'] },
    ],
  };
  window.post('__qa', { stage: 'review-change', args });
  await wait(() => q('.proof-pair svg') && q('[data-action="approve"]:enabled'), '逐次审批');
  const count = (selector) => document.querySelectorAll('.proof-pair ' + selector).length;
  check(
    count('svg') === 2 && count('.created') === 2 && count('.deleted') === 2 && count('.updated') === 2,
    '前后差异标记',
  );
  check(doc().revision === args.baseRevision && doc().nodes[2].id === c.id, '预览未写入原图');
  await capture('capture-review');
  if (!q('[data-action="reviewView"]').hidden) {
    dialog('reviewView');
    check(q('.proof-pair.full'), '全图切换');
    dialog('reviewView');
  }
  await changed('审批', () => dialog('approve'));
  check(
    doc().nodes[1].params.title === '统计检验' && doc().nodes[2].id !== c.id && doc().edges.length === 2,
    '事务提交',
  );
  dialog('close');
  window.post('bridge', { enabled: false });
  await wait(() => !state().enabled, '断开连接');
  await undo();
  check(doc().nodes[2].id === c.id && doc().edges.length === 2, '撤销整个局部重绘');
  signal('view-min');
  await wait(() => innerWidth === 830, '最小窗口');
  open('recognize');
  await wait(() => q('#media-open'), '打开最小识图面板');
  check(q('#dialog .body').scrollWidth <= q('#dialog .body').clientWidth + 1, '最小窗口水平溢出');
  dialog('close');
  signal('figures-ok');
})().catch((e) => window.post('__qa', { stage: 'failed', error: String(e) + ' ' + e.stack }));
