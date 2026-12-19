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
    for (let i = 0; i < 230; i++) {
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

  const select = async (ids) => {
    window.post('select', { ids });
    await wait(() => state().selected.join() === ids.join(), '选择');
  };
  const doEdit = (ops) =>
    changed('构造几何图', () => window.post('edit', { revision: doc().revision, label: '形状对照', ops }));
  const node = (id) => doc().nodes.find((n) => n.id === id);
  const mark = async (label) => {
    open('versions');
    await wait(() => q('#version-save:enabled'), '版本列表');
    input('#version-name', label);
    click('#version-save');
    await wait(
      () =>
        q('#version-list button[aria-pressed=true] b')?.textContent === label &&
        q('#version-detail img')?.naturalWidth,
      '版本已保存',
    );
    dialog('close');
  };
  act('workshop', '#bar');
  await capture('capture-tools');
  dialog('close');
  await mark('初始示意图');
  act('pageAdd', 'footer');
  input('#sheet-name', '图形运算');
  input('#sheet-w', 125);
  input('#sheet-h', 72);
  await changed('新增画板', () => dialog('pageConfirm'));
  await doEdit([
    { op: 'node.create', bind: '$box', type: 'core.shape', atMm: [16, 17] },
    { op: 'node.resize', id: '$box', patch: { w: 48, h: 38 } },
    { op: 'node.create', bind: '$disk', type: 'core.ellipse', atMm: [43, 11] },
    { op: 'node.resize', id: '$disk', patch: { w: 47, h: 47 } },
    { op: 'node.create', bind: '$target', type: 'core.shape', atMm: [95, 30] },
    { op: 'node.resize', id: '$target', patch: { w: 20, h: 16 } },
  ]);
  const [a, b, c] = doc().order;
  await select([a]);
  act('appearance', '#right');
  await wait(() => q('#style-strokePt'), '线宽控件');
  input('#style-strokePt', '1.4');
  input('#style-fill', '#98d5d0');
  input('#style-accent', '#16645e');
  await ready();
  await capture('capture-styles');
  await accept();
  check(node(a).overrides.strokePt === 1.4, '设置外观');
  await select([a]);
  act('brush', '#right');
  await wait(() => q('#desk').classList.contains('brush-tool'), '格式刷激活');
  await capture('capture-brush');
  await changed('格式刷点击', () =>
    q('#canvas g[data-id="' + c + '"]').dispatchEvent(
      new PointerEvent('pointerdown', { bubbles: true, button: 0 }),
    ),
  );
  check(node(c).overrides.strokePt === 1.4 && node(c).overrides.fill === node(a).overrides.fill, '粘贴外观');
  await select([a, b]);
  open('boolean');
  await ready();
  for (const key of ['intersection', 'xor', 'difference']) {
    click('input[name=operation][value=' + key + ']');
    await ready();
  }
  await capture('capture-boolean');
  await accept();
  check(
    doc().nodes.length === 2 &&
      doc().nodes.some((n) => n.type === 'core.vector' && n.overrides.strokePt === 1.4),
    '布尔运算',
  );
  await undo();
  check(node(a) && node(b) && node(c), '布尔撤销');
  await changed('布尔重做', () => act('redo', '#bar'));
  await select(doc().order);
  open('panels');
  input('#panels-from', 'items');
  input('#panels-labels', 'upper');
  await ready();
  await accept();
  check(doc().nodes.some((n) => n.name === '(B)') && doc().groups.length === 2, '选区生成子图');
  await undo();
  await select([]);
  open('panels');
  await ready();
  click('#panels-list button[data-move="1"]');
  input('#panels-name', 'Figure 1 · 组合对照');
  await ready();
  await capture('capture-panels');
  await accept();
  check(
    state().pages.length === 3 &&
      doc().nodes.some((n) => n.name === '(a)') &&
      doc().nodes.some((n) => n.name === '(b)'),
    '画板组合',
  );
  const composite = state().activePage;
  await mark('投稿前合图');
  open('versions');
  await wait(() => q('#version-page option:nth-child(3)'), '多画板预览');
  input('#version-page', 2);
  q('#version-page').dispatchEvent(new Event('change', { bubbles: true }));
  await wait(() => q('#version-page')?.value === '2' && q('#sci-apply:enabled'), '切换预览');
  await capture('capture-versions');
  click('#version-list button:last-child');
  await wait(() => q('#sci-apply:enabled') && !q('#version-page'), '预览初稿');
  await accept();
  check(state().activePage === initial && state().pages.length === 1 && state().dirty, '历史版本回退');
  await undo();
  check(state().activePage === composite && state().pages.length === 3, '撤销历史版本恢复');
  await capture('capture-final');
  signal('view-min');
  await wait(() => innerWidth === 830, '最小窗口');
  for (const key of ['versions', 'panels']) {
    open(key);
    const dialogEl = q('#dialog');
    check(
      dialogEl.scrollWidth <= dialogEl.clientWidth + 1 &&
        q('#dialog .foot').getBoundingClientRect().bottom <= innerHeight,
      '窄屏 ' + key,
    );
    dialog('close');
  }
  signal('production-ok');
})().catch((e) => window.post('__qa', { stage: 'failed', error: String(e) + ' ' + e.stack }));
