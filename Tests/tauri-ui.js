// Run only in the isolated debug workspace. The host uses disposable settings,
// an empty pack store, and no system clipboard or interactive file dialogs.
(async () => {
  const q = (selector) => document.querySelector(selector);
  const state = () => window.snapshot;
  const doc = () => state().doc;
  const signal = (stage) => window.post('__qa', { stage });
  async function capture(stage) {
    window.__scidrawCaptured = null;
    signal(stage);
    await wait('窗口快照', () => window.__scidrawCaptured !== null);
    expect(window.__scidrawCaptured, '窗口快照失败');
  }
  function expect(ok, description) {
    if (!ok) throw new Error(description);
  }
  async function wait(name, test) {
    const deadline = Date.now() + 15000;
    while (!test()) {
      const problem = q('#dialog[open] #problem')?.textContent || q('#toast:not([hidden])')?.textContent;
      expect(
        Date.now() < deadline,
        '超时 ' + name + '，修订 ' + state()?.doc.revision + ' ' + (problem || ''),
      );
      await new Promise((resolve) => setTimeout(resolve, 25));
    }
  }
  function click(selector) {
    const el = q(selector);
    expect(el && !el.disabled, '无法点击 ' + selector);
    el.click();
  }
  function change(selector, value, type = 'change') {
    const el = q(selector);
    expect(el, '未找到字段 ' + selector);
    el.value = String(value);
    el.dispatchEvent(new Event(type, { bubbles: true }));
  }
  function pointer(el, type, x, y, option = false) {
    el.dispatchEvent(
      new PointerEvent(type, {
        view: window,
        bubbles: true,
        cancelable: true,
        pointerType: 'mouse',
        pointerId: 1,
        isPrimary: true,
        altKey: option,
        button: 0,
        buttons: type === 'pointerup' ? 0 : 1,
        clientX: x,
        clientY: y,
      }),
    );
  }
  function gesture(selector, dy = 0) {
    const element = q(selector);
    expect(element, '找不到对象 ' + selector);
    const rect = element.getBoundingClientRect();
    const x = rect.left + rect.width / 2,
      y = rect.top + rect.height / 2;
    pointer(element, 'pointerdown', x, y);
    if (dy) pointer(window, 'pointermove', x, y + dy);
    pointer(window, 'pointerup', x, y + dy);
  }
  const revision = (n) => wait('修订 ' + n, () => doc().revision === n);
  async function undo() {
    const before = doc().revision;
    click('#bar [data-action=undo]');
    await revision(before + 1);
  }
  async function blank(title) {
    click('.brand');
    click('#menu [data-action=new]');
    change('#newTitle', title, 'input');
    click('#dialog [data-action=create]');
    await wait(
      title,
      () => doc().title === title && doc().revision === 0 && !doc().nodes.length && !q('dialog[open]'),
    );
  }
  const canvasRect = () => q('#canvas').getBoundingClientRect();
  const scale = () => canvasRect().width / doc().boards[0].widthMm;
  const active = (id) => q('#bar [data-action=' + id + ']').getAttribute('aria-checked') === 'true';
  async function toggle(id, value) {
    if (active(id) !== value) click('#bar [data-action=' + id + ']');
    await wait(
      id + ' ' + value,
      () => active(id) === value && (id === 'snap' ? state().snapEnabled : state().gridPrefs.snap) === value,
    );
  }
  async function move(label, x, y, { smart = false, grid = false, option = false, spacing = false } = {}) {
    const n = doc().nodes[2],
      f = n.frameMm,
      start = doc().revision,
      page = canvasRect(),
      unit = scale();
    const dispatch = (el, type, a, b, bias = 0) =>
      pointer(
        el,
        type,
        page.left + (a + f.w / 2) * unit + bias,
        page.top + (b + f.h / 2) * unit + bias,
        option,
      );
    const retained = q('#canvas g[data-id="' + n.id + '"]');
    const content = retained.firstElementChild;
    const unaffected = q('#canvas g[data-id="' + doc().nodes[0].id + '"]');
    dispatch(retained, 'pointerdown', f.x, f.y);
    dispatch(window, 'pointermove', (f.x + x) / 2, (f.y + y) / 2);
    dispatch(window, 'pointermove', x, y, 3);
    expect(retained.isConnected && content === retained.firstElementChild && unaffected.isConnected,
      label + ' 移动时重新生成了 SVG 图形');
    expect(
      Boolean(q('#snap-guides')) === smart && Boolean(q('#grid-marker')) === grid,
      label + ' 预览辅助线不符',
    );
    if (spacing) expect(q('#snap-guides [data-gap]'), label + ' 未标注等距间隔');
    if (spacing) await capture('capture-snap');
    expect(doc().revision === start, label + ' 预览修改了修订号');
    dispatch(window, 'pointerup', x, y, 3);
    await revision(start + 1);
    expect(!q('#grid-marker') && !q('#snap-guides'), label + ' 松手后仍显示辅助线');
    const result = doc().nodes[2].frameMm;
    const dx = (result.x - x) * unit,
      dy = (result.y - y) * unit;
    if (smart || grid)
      expect(dx === 0 && (!(spacing || grid) || dy === 0), label + ' 吸附错误 ' + JSON.stringify(result));
    else expect(Math.abs(dx - 3) < 1.1 && Math.abs(dy - 3) < 1.1, label + ' 未自由移动');
    await undo();
    expect(JSON.stringify(doc().nodes[2].frameMm) === JSON.stringify(f), label + ' 未一步撤销');
  }

  await wait('初始示例', () => state()?.doc.revision === 0 && q('#canvas .edge'));
  for (const small of [true, false]) {
    signal(small ? 'view-small' : 'view-normal');
    await wait('窗口宽度', () => innerWidth === (small ? 900 : 1280));
    click('#bar [data-action=pointer]');
    click('button[data-action="fit"]');
    await new Promise((resolve) => setTimeout(resolve, 400));
    expect(canvasRect().width > 100 && q('#bar').clientWidth <= innerWidth, '工作台布局无效 ' + [canvasRect().width, q('#bar').clientWidth, innerWidth, q('#stage').clientWidth]);
    expect(q('#bar .brand').textContent.trim() === 'SciDraw', '文件菜单品牌不符');
    expect(q('#bar').scrollWidth <= q('#bar').clientWidth, '工具栏超出窗口');
    await capture(small ? 'capture-small' : 'capture');
  }
  expect(!state().dirty && !state().filename && !state().enabled, '需要独立的示例工作区');
  const strip = () => doc().nodes.find((n) => n.type === 'core.strip');
  expect(strip()?.params.highlight === 12, '采样带缺失');
  click('#bar [data-action=pointer]');
  window.post('select', { ids: [] });
  await wait('清空选区', () => !state().selected.length);
  const initialArtwork = q('#canvas g[data-id="' + strip().id + '"]');
  gesture('#canvas [data-id="' + strip().id + '"]');
  await wait(
    '采样带属性',
    () => state().selected[0] === strip().id && q('[data-field=highlight]')?.value === '12',
  );
  expect(initialArtwork && initialArtwork === q('#canvas g[data-id="' + strip().id + '"]'),
    '只改变选区不应重建图形');
  expect(q('#canvas [data-grips] [data-id="' + strip().id + '"]'), '采样带缺少选中手柄');
  const artwork = () => q('#canvas g[data-id="' + strip().id + '"]').innerHTML;
  const savedArtwork = artwork();
  const high = q('[data-field=highlight]');
  high.value = '10';
  high.dispatchEvent(new Event('input', {bubbles:true}));
  expect(artwork() !== savedArtwork, '采样带预览未更新');
  high.value = '';
  high.dispatchEvent(new Event('input', {bubbles:true}));
  high.dispatchEvent(new Event('change', {bubbles:true}));
  expect(artwork() === savedArtwork && q('[data-field=highlight]').value === '12' && doc().revision === 0, '无效输入没有撤掉采样预览');
  change('[data-field=highlight]', 10);
  await revision(1);
  expect(strip().params.highlight === 10 && q('#normal').textContent === '15', '采样带参数更新失败');
  await undo();
  expect(strip().params.highlight === 12, '撤销未还原采样带');
  click('#bar [data-action=redo]');
  await revision(3);
  expect(strip().params.highlight === 10, '重做未恢复采样带');
  gesture('#canvas .edge', 30);
  await revision(4);
  expect(doc().edges[0].points.length > 0, '未写入折点');
  signal('manual-ok');

  await blank('自动对齐与网格');
  window.post('gridPrefs', { rulers: true, visible: true, snap: false, step: 5 });
  await toggle('snap', true);
  await wait(
    '标尺和网格',
    () =>
      state().gridPrefs.step === 5 &&
      !active('gridSnap') &&
      !q('#ruler-x').hidden &&
      !q('#paper-grid').hidden,
  );
  window.post('edit', {
    revision: 0,
    label: '插入三个矩形',
    ops: [
      [18, 37],
      [106, 37],
      [42, 65],
    ].map((atMm) => ({ op: 'node.create', type: 'core.shape', atMm })),
  });
  await revision(1);
  window.post('select', { ids: [doc().nodes[2].id] });
  await wait(
    '选择第三个矩形',
    () => state().selected.length === 1 && state().selected[0] === doc().nodes[2].id,
  );
  await toggle('snap', false);
  await move('智能对齐关闭', 62, 37);
  await toggle('snap', true);
  await move('Option 自由拖动', 62, 37, { option: true });
  await move('等间距', 62, 37, { smart: true, spacing: true });
  window.post('edit', {
    revision: doc().revision,
    label: '改变尺寸',
    ops: [{ op: 'node.resize', id: doc().nodes[2].id, patch: { w: 18, h: 10 } }],
  });
  await revision(8);
  await move('边缘对齐', 18, 68, { smart: true });
  await move('中心对齐', 21, 68, { smart: true });
  signal('alignment-ok');

  const originMatches = () => {
    const ruler = q('#ruler-x'),
      x = ruler.querySelector('text[data-mm="0"]'),
      y = q('#ruler-y text[data-mm="0"]');
    return (
      x &&
      y &&
      Math.abs(ruler.getBoundingClientRect().left + Number(x.getAttribute('x')) - canvasRect().left) < 1 &&
      Math.abs(y.getScreenCTM().f - canvasRect().top) < 1
    );
  };
  await wait('标尺零点', originMatches);
  const width = canvasRect().width;
  click('footer [data-action=minus]');
  await wait('缩放同步标尺', () => canvasRect().width < width * 0.95 && originMatches());
  const left = canvasRect().left;
  q('#desk').dispatchEvent(
    new WheelEvent('wheel', { bubbles: true, cancelable: true, deltaX: -17, deltaY: -9 }),
  );
  await wait('平移同步标尺', () => Math.abs(canvasRect().left - left - 17) < 1 && originMatches());
  click('footer [data-action=fit]');
  await wait('重置视口', () => Math.abs(canvasRect().width - width) < 1 && originMatches());
  await toggle('gridSnap', true);
  expect(doc().revision === 12, '缩放或开关修改了文档');
  await move('横向智能对齐优先，纵向网格吸附', 18, 70, { smart: true, grid: true });
  await toggle('snap', false);
  await move('5 mm 网格', 65, 35, { grid: true });
  await move('暂时禁用网格', 65, 35, { option: true });
  gesture('#canvas [data-resize="11"]', 5 * scale());
  await revision(19);
  const resized = doc().nodes[2].frameMm;
  expect(resized.x === 42 && resized.y === 65 && resized.w === 18 && resized.h === 15, '尺寸吸附错误');
  await undo();
  click('#bar [data-action=gridSettings]');
  expect(
    !q('#grid-popover').hidden &&
      [...q('#grid-step').options].map((o) => o.value).join() === '0.5,1,2,2.5,5,10,20',
    '网格选项不完整',
  );
  await capture('capture-grid');
  click('#rulers-visible');
  await wait('隐藏标尺', () => q('#ruler-x').hidden && q('#ruler-y').hidden && !state().gridPrefs.rulers);
  click('#grid-visible');
  await wait('隐藏网格', () => q('#paper-grid').hidden && !state().gridPrefs.visible);
  change('#grid-step', 2.5);
  await wait('2.5 mm 网格', () => state().gridPrefs.step === 2.5);
  click('#bar [data-action=gridSettings]');
  await move('隐藏网格仍按间距吸附', 62.5, 37.5, { grid: true });
  await toggle('gridSnap', false);
  await move('关闭两种对齐', 65, 35);
  expect(doc().revision === 24, '偏好设置写入了工程');
  window.post('gridPrefs', { rulers: true, visible: true, step: 5 });
  await toggle('snap', true);
  await wait(
    '恢复显示偏好',
    () => !q('#ruler-x').hidden && !q('#paper-grid').hidden && state().gridPrefs.step === 5,
  );
  signal('rulers-grid-ok');

  await blank('组件库测试');
  if (q('#left').hidden) click('footer [data-action=left]');
  expect(window.scidrawGraphics('ShapeLibrary.groups').reduce((n, group) => n + group[2], 0) >= 11192, '离线图形库不完整');
  const tiles = q('#tiles');
  const near = tiles.querySelector('[data-tile^="core.lib-"]');
  await wait('首屏缩略图', () => near?.querySelector('svg path'));
  const firstIcon = near.querySelector('svg').outerHTML;
  tiles.scrollTop = tiles.scrollHeight;
  await wait('回收已离屏的缩略图', () => !near.querySelector('svg') &&
    tiles.querySelector('.shape-group:last-child [data-tile] svg path'));
  tiles.scrollTop = 0;
  await wait('重新载入首屏缩略图', () => near.querySelector('svg')?.outerHTML === firstIcon);
  const diamond = 'core.lib-diamond';
  change('#query', '菱形', 'input');
  await wait('菱形缩略图', () => q('[data-tile="' + diamond + '"] svg path'));
  if (!state().shapePrefs.favorites.includes(diamond)) click('[data-favorite="' + diamond + '"]');
  await wait('收藏', () => state().shapePrefs.favorites.includes(diamond));
  click('[data-action=favorites]');
  click('[data-tile="' + diamond + '"]');
  await wait(
    '插入菱形',
    () =>
      doc().nodes[0]?.type === diamond &&
      state().shapePrefs.recent.includes(diamond) &&
      q('[data-field=title]'),
  );
  change('[data-field=title]', '评估');
  await wait('修改组件标题', () => doc().nodes[0].params.title === '评估');
  expect(!('stencilDelta' in state()), '状态中保留了已经解码的路径');
  const diamondMarkup = q('#canvas').innerHTML;
  const originalNode = q('#canvas g[role=img]').outerHTML;
  const originalId = doc().nodes[0].id;
  await undo();
  await undo();
  expect(!doc().nodes.length, '撤销插入后图形仍在画板内');
  for (let step = 0; step < 2; ++step) {
    const next = doc().revision + 1;
    click('#bar [data-action=redo]');
    await revision(next);
  }
  expect(q('#canvas g[role=img]')?.outerHTML === originalNode, '重做后图形路径或标题未正确恢复');
  window.post('select', {ids:[originalId]});
  await wait('重新选中已恢复的菱形', () => state().selected[0] === originalId);
  expect(q('#canvas').innerHTML === diamondMarkup, '重新选中后控制柄或图形与原图不同');
  change('#library-group', '电气与电子');
  await wait('子分类', () => !q('#library-source').hidden && q('#tiles [data-tile] svg path'));
  click('[data-action=libNext]');
  expect(q('#library-page').value === '2', '图形库翻页失败');
  change('#library-source', '电气 · 电阻');
  await wait(
    '电阻预览',
    () => q('#library-source').value === '电气 · 电阻' && q('#tiles [data-tile] svg path'),
  );
  const tile = q('#tiles [data-tile]'),
    transfer = new DataTransfer(),
    page = canvasRect();
  function dragEvent(target, type) {
    const event = new MouseEvent(type, {
      bubbles: true,
      cancelable: true,
      clientX: page.left + 35 * scale(),
      clientY: page.top + 25 * scale(),
    });
    Object.defineProperty(event, 'dataTransfer', { value: transfer });
    target.dispatchEvent(event);
  }
  dragEvent(tile, 'dragstart');
  dragEvent(q('#desk'), 'dragover');
  expect(q('#placement') && doc().nodes.length === 1, '组件拖入预览异常');
  dragEvent(q('#desk'), 'drop');
  dragEvent(tile, 'dragend');
  await wait(
    '拖入电阻',
    () => doc().nodes.length === 2 && doc().nodes[1].type.startsWith('core.lib-d-') && !q('#placement'),
  );
  await capture('capture-library');
  change('#library-group', '');
  signal('library-ok');

  await blank('论文插件示例');
  const pack = 'org.example.paper@1.0.1',
    template = pack + '/sampling';
  expect(!state().installed.some((p) => p.key === pack), '请使用未安装论文示例的独立测试环境');
  click('#bar [data-action=plugins]');
  expect(
    q('#paper-prompt')?.textContent === PaperPrompt && PaperPrompt.includes('checksums.json'),
    '提示词缺失',
  );
  change('#paper-figures', '图 2b、图 4', 'input');
  q('#paper-preview').open = true;
  const prompt = q('#paper-prompt').textContent;
  expect(prompt.includes('图 2b、图 4') && prompt.includes('.scidrawpack'), '未生成指定图号的提示词');
  expect(prompt.includes('SciDraw'), '提示词缺少软件名称');
  await capture('capture-prompt');
  click('[data-action=copyPaperPrompt]');
  await wait('复制提示词', () => q('#problem.positive')?.textContent.includes('复制'));
  click('[data-action=paperDemo]');
  await wait('安装论文插件', () => !q('dialog[open]') && state().catalog.some((c) => c.type === template));
  change('#query', template, 'input');
  click('[data-tile="' + template + '"]');
  await wait(
    '插入论文模板',
    () => doc().nodes.length === 2 && doc().edges.length === 1 && doc().nodes[1].params.highlight === 4,
  );
  click('#bar [data-action=plugins]');
  click('dialog [data-action=remove][data-key="' + pack + '"]');
  await wait(
    '卸载插件',
    () => !state().installed.some((p) => p.key === pack) && !state().catalog.some((c) => c.type === template),
  );
  expect(doc().nodes.every((n) => n.snapshot) && q('#canvas .edge'), '卸载后现有实例丢失');
  q('dialog[open]')?.close();
  signal('ui-ok');
})().catch((err) => window.post('__qa', { stage: 'failed', error: String(err) + ' ' + err.stack }));
