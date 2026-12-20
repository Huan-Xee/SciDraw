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
  open('chart');
  await ready();
  check(q('#chart-series input:checked') && q('#chart-stats').textContent.includes('9 行'), '默认数据');
  await capture('capture-line');
  click('#chart-open');
  await wait(() => q('#chart-sheet option:nth-child(2)') && !q('#sci-apply').disabled, '导入 Excel');
  check(q('#chart-sheet').options[0].textContent === '时间序列', '工作表名称');
  click('[data-kind=scatter]');
  await ready();
  await capture('capture-scatter');
  const changeSheet = q('#chart-sheet');
  changeSheet.value = '1';
  changeSheet.dispatchEvent(new Event('change', { bubbles: true }));
  await wait(
    () => q('#chart-source').value.includes('R8') && q('#problem')?.textContent.includes('数值'),
    '分类列不能作散点横轴',
  );
  click('[data-kind=box]');
  await ready();
  q('#chart-stats details').open = true;
  check(q('#chart-stats tr:nth-child(1) td:last-child')?.textContent === '1', '检测离群值');
  check(q('#chart-stats').textContent.includes('缺失 1 项'), '稀疏表不补零');
  await capture('capture-box');
  click('[data-kind=heat]');
  input('#chart-title', '分组重复测量');
  await ready();
  await capture('capture-heat');
  await accept();
  const plot = doc().nodes[0];
  check(
    plot.type === 'core.chart' && plot.params.kind === 'heat' && plot.params.data[5][2] === '',
    '表格入图',
  );
  check(q('#canvas [data-id="' + plot.id + '"] rect'), '热力图画布');
  await capture('capture-plot');
  window.post('select', { ids: [plot.id] });
  await wait(() => q('[data-action=editChart]'), '图表属性');
  act('editChart', '#right');
  await ready();
  check(q('#chart-source').value.includes('R8') && q('#chart-title').value === '分组重复测量', '保留数据');
  input('#chart-source', 'X,Y,Z\n0,1,2\n1,4,8\n2,7,9');
  check(q('#sci-apply').disabled, '编辑数值时预览失效');
  click('[data-kind=line]');
  await ready();
  await accept();
  check(
    doc().nodes[0].id === plot.id &&
      doc().nodes[0].params.kind === 'line' &&
      doc().nodes[0].params.data[3][1] === '7',
    '更新原图表',
  );
  await undo();
  check(doc().nodes[0].params.kind === 'heat', '还原图表和表格');
  open('photo');
  const photoReady = () =>
    wait(
      () => q('#sci-apply:enabled') && q('#photo-result image')?.getAttribute('href')?.startsWith('blob:'),
      '预览照片',
    );
  await wait(() => q('#photo-result'), '实验照片面板');
  click('#media-open');
  await photoReady();
  check(!q('#photo-scale').checked && q('#photo-size').textContent.includes('1417'), '没有虚构的比例尺');
  input('#photo-limit', '1024');
  await wait(
    () => q('#photo-size').textContent.includes('1024') && !q('#photo-resize').hidden,
    '用户选择嵌入尺寸',
  );
  check(q('#sci-apply').disabled, '缩小图像须确认');
  click('#photo-accept');
  await photoReady();
  click('#photo-scale');
  check(q('#sci-apply').disabled, '无标定时不能生成比例尺');
  input('#photo-per', '0.25');
  input('#photo-length', '50');
  await photoReady();
  const sourcePhoto = q('#media-photo img').getBoundingClientRect();
  const pickPhoto = (kind, x, y) =>
    q('#media-photo').dispatchEvent(
      new PointerEvent(kind, {
        pointerId: 5,
        bubbles: true,
        button: 0,
        clientX: sourcePhoto.x + x * sourcePhoto.width,
        clientY: sourcePhoto.y + y * sourcePhoto.height,
      }),
    );
  pickPhoto('pointerdown', 0.22, 0.23);
  pickPhoto('pointermove', 0.4, 0.45);
  pickPhoto('pointerup', 0.4, 0.45);
  await photoReady();
  check(q('#photo-result').querySelectorAll('image').length === 2, '缩放预览');
  input('#photo-zoom', '9');
  await wait(() => q('#problem')?.textContent.includes('放大图过大'), '倍率超限');
  check(q('#sci-apply').disabled, '无效倍率不能提交');
  input('#photo-zoom', '2');
  await photoReady();
  click('#photo-mark');
  input('#mark-text-0', '观察区 A');
  input('#photo-side-0', 'left');
  pickPhoto('pointerdown', 0.489, 0.614);
  await photoReady();
  check(
    q('#photo-result').textContent.includes('50 µm') && q('#photo-result').textContent.includes('观察区 A'),
    '比例尺与标注',
  );
  await capture('capture-photo');
  await accept();
  const photo = doc().nodes[0];
  check(
    photo.type === 'core.photo' &&
      !('photoData' in photo) &&
      photo.params.original[0] === 1417 &&
      photo.params.pixels[0] === 1024,
    '像素与画布隔离',
  );
  await wait(() => q('#canvas image')?.getAttribute('href')?.startsWith('blob:'), '照片显示');
  check(
    Math.abs(photo.params.marks[0].x - 0.489) < 0.01 && Math.abs(photo.params.marks[0].y - 0.614) < 0.01,
    '定点标注',
  );
  await capture('capture-micrograph');
  window.post('select', { ids: [photo.id] });
  await wait(() => q('[data-action=editPhoto]'), '照片属性');
  act('editPhoto', '#right');
  await photoReady();
  check(
    q('#photo-enlarge').checked && q('#photo-per').value === '0.25' && q('#mark-text-0').value === '观察区 A',
    '恢复标注',
  );
  await capture('capture-photo-edit');
  input('#photo-length', '40');
  input('#mark-text-0', '位置 B');
  await photoReady();
  await accept();
  check(doc().nodes[0].id === photo.id && doc().nodes[0].params.scale.length === 40, '更新照片');
  await undo();
  check(doc().nodes[0].params.scale.length === 50, '撤销标定修改');
  open('preflight');
  await wait(
    () =>
      q('#sci-photo-ppi') &&
      q('#sci-minppi:enabled') &&
      q('#sci-result').textContent.includes('局部放大图的实际'),
    'PDF 图片预检',
  );
  input('#sci-format', 'svg');
  input('#sci-minppi', '130');
  await wait(
    () =>
      q('#sci-result').textContent.includes('局部放大图的实际') &&
      !q('#sci-result').textContent.includes('照片的实际'),
    'SVG 插图分辨率',
  );
  dialog('close');
  signal('view-min');
  await wait(() => innerWidth === 830, '最小窗口');
  open('recognize');
  await wait(() => q('#media-open'), '打开最小识图面板');
  check(q('#dialog .body').scrollWidth <= q('#dialog .body').clientWidth + 1, '最小窗口水平溢出');
  dialog('close');
  open('chart');
  await ready();
  check(q('#dialog .body').scrollWidth <= q('#dialog .body').clientWidth + 1, '图表最小窗口宽度');
  dialog('close');
  open('photo');
  await wait(() => q('#photo-result'), '最小照片面板');
  click('#media-open');
  await photoReady();
  click('#photo-mark');
  await photoReady();
  check(q('#dialog .body').scrollWidth <= q('#dialog .body').clientWidth + 1, '照片最小窗口宽度');
  await capture('capture-photomin');
  dialog('close');
  open('chart');
  await ready();
  input('#chart-source', 'A,Time,private,B\n2,0,8,3\n3,1,10,4');
  await ready();
  input('#chart-x', '1');
  check(!q('#chart-series [value="1"]').checked, '横轴列从数据系列中移除');
  click('#chart-series [value="2"]');
  click('#chart-series [value="0"]');
  click('#chart-current');
  await ready();
  await accept();
  const inserted = doc().nodes.find((n) => n.type === 'core.chart');
  check(
    doc().nodes.length === 2 &&
      doc().nodes.some((n) => n.id === photo.id) &&
      inserted?.params.x === 1 &&
      inserted.params.series.join(',') === '0,2' &&
      inserted.params.data[0].join(',') === 'A,Time,B' &&
      inserted.params.data[1].join(',') === '2,0,3',
    '只保存所选列并在当前照片画板正确映射横轴',
  );
  await undo();
  check(doc().nodes.length === 1 && doc().nodes[0].id === photo.id, '撤销插入且保留照片');
  signal('figures-ok');
})().catch((e) => window.post('__qa', { stage: 'failed', error: String(e) + ' ' + e.stack }));
