// Real webview controls, disposable workspace, no access to the user's documents.
(async () => {
  const q = (s) => document.querySelector(s);
  const state = () => window.snapshot;
  const doc = () => state().doc;
  const signal = (stage) => window.post('__qa', { stage, dpr: window.devicePixelRatio });
  const delay = (n) => new Promise((resolve) => setTimeout(resolve, n));
  const check = (value, message) => {
    if (!value) throw new Error(message);
  };
  async function wait(test, name) {
    for (let i = 0; i < 230; i++) {
      if (test()) return;
      await delay(25);
    }
    throw new Error(
      name +
      ' / viewport ' + innerWidth + ' DPR ' + devicePixelRatio + ' / ' +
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
  function pointer(el, type, x, y, options = {}) {
    el.dispatchEvent(
      new PointerEvent(type, {
        view: window,
        bubbles: true,
        cancelable: true,
        pointerType: 'mouse',
        pointerId: 1,
        isPrimary: true,
        button: 0,
        buttons: type === 'pointerup' ? 0 : 1,
        clientX: x,
        clientY: y,
        ...options,
      }),
    );
  }
  function drag(el, x, y, opts = {}) {
    const rect = el.getBoundingClientRect();
    pointer(el, 'pointerdown', rect.left + rect.width / 2, rect.top + rect.height / 2, opts);
    pointer(window, 'pointermove', x, y, opts);
    pointer(window, 'pointerup', x, y, opts);
  }
  const frame = () => q('#canvas').getBoundingClientRect();
  const unit = () => frame().width / doc().boards[0].widthMm;
  const guide = (sel, x, y) => drag(q(sel), frame().left + unit() * x, frame().top + unit() * y);
  const select = async (ids) => {
    window.post('select', { ids });
    await wait(() => state().selected.join() === ids.join(), '选择对象');
  };
  const arrange = (key) => changed(key, () => click('#arrange-panel [data-arrange="' + key + '"]'));
  const undo = () => changed('撤销', () => act('undo', '#bar'));
  await wait(() => state()?.pages?.length === 1 && q('#canvas .edge'), '单画板兼容');
  const first = state().activePage;
  const original = JSON.stringify(doc().nodes);
  signal('view-normal');
  await wait(() => innerWidth === 1280, '正常窗口 ' + devicePixelRatio);
  act('pageAdd', 'footer');
  q('#sheet-name').value = '实验结果';
  q('#sheet-w').value = 180;
  q('#sheet-h').value = 120;
  await changed('新建画板', () => dialog('pageConfirm'));
  const second = state().activePage;
  check(first !== second && !doc().nodes.length && doc().boards[0].heightMm === 120, '画板独立性');
  await wait(() => q('.page-list [aria-current]')?.textContent === '实验结果', '标签');
  await delay(150);
  window.post('gridPrefs', { rulers: true, visible: false, snap: false, step: 5 });
  await wait(() => !q('#ruler-x').hidden, '标尺');
  await changed('从上标尺拉线', () => guide('#ruler-x', 80, 26));
  await changed('从左标尺拉线', () => guide('#ruler-y', 36, 40));
  check(
    doc().guides[0].axis === 'y' &&
      Math.abs(doc().guides[0].mm - 26) < 0.3 &&
      doc().guides[1].axis === 'x' &&
      Math.abs(doc().guides[1].mm - 36) < 0.3,
    '参考线位置',
  );
  const at = (x, y) => document.elementFromPoint(frame().left + unit() * x, frame().top + unit() * y);
  check(at(36, 42)?.hasAttribute('data-guide'), '标尺参考线未响应指针');
  await changed('改参考线位置', () => guide('[data-guide="1"]', 45, 30));
  q('[data-guide="1"]').dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  q('#guide-mm').value = 42;
  await changed('精确输入', () => dialog('guideConfirm'));
  check(doc().guides[1].mm === 42, '参考线精度');
  await changed('拖出删除', () => guide('[data-guide="1"]', -5, 40));
  check(doc().guides.length === 1, '删除参考线');
  await undo();
  check(doc().guides[1].mm === 42, '参考线撤销');
  if (navigator.userAgent.includes('Windows')) {
    const key = (target, options = {}) =>
      target.dispatchEvent(new KeyboardEvent('keydown', {
        key: 'y', ctrlKey: true, bubbles: true, cancelable: true, ...options,
      }));
    const before = doc().revision;
    check(key(q('#query')), '输入框不应接管画布重做');
    check(key(q('#desk'), { isComposing: true }), '输入法组合不应触发重做');
    check(key(q('#desk'), { altKey: true }), 'AltGr 不应触发重做');
    await delay(80);
    check(doc().revision === before && doc().guides.length === 2, '输入时画稿已变化');
    q('#desk').focus();
    await changed('Ctrl+Y 重做', () => check(!key(q('#desk')), '未接管画布重做'));
    check(doc().guides.length === 1, '重做参考线删除');
    await undo();
    check(doc().guides[1].mm === 42, '撤销重做后参考线不变');
  }
  act('gridSettings', '#bar');
  click('#guides-visible');
  check(q('#reference-lines').hidden, '隐藏参考线');
  click('#guides-visible');
  await capture('capture-guides');
  act('guideClear', '#grid-popover');
  await wait(() => !doc().guides?.length, '清空参考线');
  await undo();
  await changed('添加图形', () =>
    window.post('edit', {
      revision: doc().revision,
      label: '插入三个矩形',
      ops: [
        [12, 20],
        [69, 29],
        [129, 78],
      ].map((atMm) => ({ op: 'node.create', type: 'core.shape', atMm })),
    }),
  );
  const ids = doc().nodes.map((n) => n.id);
  check(at(18, doc().guides[0].mm)?.closest('[data-id]')?.dataset.id === ids[0], '参考线遮挡了下方图形');
  await select(ids);
  await arrange('top');
  check(
    doc().nodes.every((n) => n.frameMm.y === doc().nodes[0].frameMm.y),
    '顶对齐',
  );
  await arrange('distributeX');
  const [a, b, c] = doc().nodes.map((n) => n.frameMm.x);
  check(Math.abs(b - a - (c - b)) < 0.01, '等距分布');
  await select(ids.slice(0, 2));
  await arrange('group');
  check(doc().groups[0].members.length === 2, '编组');
  const w = doc().nodes[0].frameMm.w;
  q('#arrange-panel [data-arrange-scale]').value = '90';
  await arrange('scale');
  check(Math.abs(doc().nodes[0].frameMm.w - w * 0.9) < 0.01, '编组缩放');
  await select(ids);
  await arrange('group');
  check(doc().groups.length === 2, '嵌套组');
  await select([]);
  const node = () => q('#canvas g[data-id="' + ids[0] + '"]');
  const r = node().getBoundingClientRect();
  const before = doc().nodes.map((n) => n.frameMm.y);
  await changed('编组拖动', () =>
    drag(node(), r.left + r.width / 2, r.top + r.height / 2 + 30, { altKey: true }),
  );
  const delta = doc().nodes.map((n, i) => n.frameMm.y - before[i]);
  check(delta[0] > 0 && delta.every((d) => Math.abs(d - delta[0]) < 0.01), '整体移动');
  await arrange('ungroup');
  check(doc().groups.length === 1, '解开外层');
  await select(ids);
  await capture('capture-arrange');
  await arrange('ungroup');
  await select(ids);
  await arrange('sameSize');
  check(
    doc().nodes.every((n) => n.frameMm.w === doc().nodes[0].frameMm.w),
    '统一尺寸',
  );
  await arrange('grid');
  await select(ids.slice(0, 2));
  await arrange('group');
  act('pages', 'footer');
  await capture('capture-pages');
  const rowAction = (key) => click('#dialog [data-action="' + key + '"][data-page="' + second + '"]');
  rowAction('pageRename');
  q('#sheet-name').value = '图 2 · 模型对比';
  await changed('改名', () => dialog('pageConfirm'));
  check(q('#caption').firstElementChild.textContent === '图 2 · 模型对比', '画板标题未更新');
  act('pages', 'footer');
  await changed('排序', () => rowAction('pageUp'));
  check(state().pages[0].id === second, '排序结果');
  act('pages', 'footer');
  await changed('复制画板', () => rowAction('pageDuplicate'));
  check(
    state().pages.length === 3 &&
      doc().groups.length === 1 &&
      doc().guides.length === 2 &&
      !doc().nodes.some((n) => ids.includes(n.id)),
    '画板复制',
  );
  act('pages', 'footer');
  click('#dialog [data-action="pageRemove"][data-page="' + state().activePage + '"]');
  await changed('删除画板', () => dialog('pageConfirm'));
  await undo();
  check(state().pages.length === 3, '恢复已删除画板');
  await changed('重做', () => act('redo', '#bar'));
  const revision = doc().revision;
  for (const page of [first, second]) {
    click('.page-list [data-page="' + page + '"]');
    await wait(() => state().activePage === page, '切页');
    check(doc().revision === revision && !state().selected.length, '切页不修改历史或带入选区');
    if (page === first)
      check(original === JSON.stringify(doc().nodes) && !doc().guides?.length, '原画板内容');
    else
      check(
        doc().guides.length === 2 && doc().groups.length === 1 && doc().nodes.length === 3,
        '恢复画板内容',
      );
  }
  act('arrange', '#bar');
  check(q('#dialog [data-arrange="auto"]:enabled'), '整板智能排版');
  await changed('智能排版', () => click('#dialog [data-arrange="auto"]'));
  await undo();
  for (const [event, w] of [
    ['view-min', 830],
    ['view-boundary', 1120],
    ['view-mid', 1121],
    ['view-normal', 1280],
  ]) {
    signal(event);
    // The 1121 CSS-pixel target is 1401.25 device pixels at 125%. WebView2
    // may round twice. Always verify the actual media query on both sides.
    const fractional = navigator.userAgent.includes('Windows') && w === 1121 && devicePixelRatio === 1.25;
    await wait(() => innerWidth === w || (fractional && innerWidth === 1122), '工作台宽度 ' + w);
    await delay(180);
    check(matchMedia('(min-width: 1121px)').matches === (w >= 1121), '响应式分界 ' + w);
    for (const sel of ['#bar', 'footer', '#stage']) {
      const el = q(sel);
      check(
        el.scrollWidth <= el.clientWidth,
        sel + ' 溢出 ' + w + ' · ' + el.scrollWidth + ' / ' + el.clientWidth,
      );
    }
    const tools = q('#bar .tools').getBoundingClientRect(),
      group = q('#bar .hgroup').getBoundingClientRect();
    check(
      tools.left >= group.right && q('#bar .filename').getBoundingClientRect().width > 12,
      '标题或工具条重叠 ' + w,
    );
    check(frame().width > 100, '多画板画布尺寸异常');
  }
  window.post('__qa', {
    stage: 'workspace-ok',
    dpr: window.devicePixelRatio,
    width: window.innerWidth,
    canvasWidth: frame().width,
  });
})().catch((e) => window.post('__qa', { stage: 'failed', error: String(e) + ' ' + e.stack }));
