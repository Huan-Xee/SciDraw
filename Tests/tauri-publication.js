// Real webview controls, disposable workspace, no access to the user's documents.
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
  act('workshop', '#bar');
  await capture('capture-studio');
  dialog('journal');
  click('[data-mm="85"]');
  await ready();
  await capture('capture-journal');
  await accept();
  check(doc().boards[0].widthMm === 85, '期刊尺寸');
  await undo();
  open('preflight');
  click('[data-mm="85"]');
  await wait(() => q('.sci-stats') && q('#sci-result .card'), '字体测量');
  await capture('capture-proof');
  input('#sci-format', 'png');
  await wait(() => q('.sci-stats')?.textContent.includes('ppi'), 'PNG分辨率');
  dialog('close');
  open('palette');
  click('[data-ramp="1"]');
  await ready();
  await capture('capture-colors');
  await accept();
  await undo();

  open('importFigure');
  input(
    '#sci-source',
    '<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="55mm" viewBox="0 0 100 55"><path d="M 5 20 Q 45 0 95 20 L 90 40 H 12 Z" fill="#0072B2"/><text x="30" y="50" font-size="4">信号 A · α</text></svg>',
  );
  click('#sci-read');
  await ready();
  await capture('capture-import');
  await accept();
  check(
    doc().nodes.some((n) => n.type === 'core.vector') && doc().nodes.some((n) => n.type === 'core.text'),
    'SVG 原生路径与文字',
  );
  const vector = doc().nodes.find((n) => n.type === 'core.vector');
  window.post('select', { ids: [vector.id] });
  await wait(() => state().selected[0] === vector.id && q('#right [data-color]'), '路径可编辑');
  await changed('更改路径颜色', () => click('#right [data-color="#267F76"]'));
  check(doc().nodes.find((n) => n.id === vector.id).overrides.fill === '#267F76', '填充色');
  open('importFigure');
  input(
    '#sci-source',
    '<mxfile><diagram name="导入示意"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell parent="1" id="2" vertex="1" value="标本"><mxGeometry x="30" y="30" width="92" height="44" as="geometry"/></mxCell></root></mxGraphModel></diagram></mxfile>',
  );
  click('#sci-read');
  await ready();
  await accept();
  check(state().pages.length === 3 && doc().nodes.length === 1, 'draw.io 导入');
  await undo();
  await undo();
  await undo();
  check(state().activePage === initial && state().pages.length === 1, '撤销导入');

  open('aiDraw');
  if (navigator.userAgent.includes('Windows')) {
    const before = doc().revision;
    click('#sci-pdf');
    await wait(() => q('#sci-paper').value.includes('Multi-origin forecasting'), '读取 PDF 文字层');
    check(q('#sci-paper').value.includes('多起点预测'), '论文文字层保留中文');
    check(doc().revision === before, '读取论文不修改画稿');
    await capture('capture-paper');
  }
  input('#sci-paper', '首先，读取数据，然后去噪，随后训练，最后验证。');
  click('#sci-outline');
  await ready();
  check(JSON.parse(q('#sci-source').value).nodes.length === 4, '方法顺序提取');
  await accept();
  check(doc().nodes.length === 4 && doc().edges.length === 3, '离线步骤入图');
  await undo();
  open('aiDraw');
  input('#sci-graph', 'model');
  input('#sci-paper', '两条并行通道分别编码局部特征与全局特征，经特征融合后输出预测结果。');
  input('#sci-source', '输入 → 局部编码 → 特征融合 → 预测结果\n输入 → 全局编码 → 特征融合');
  click('#sci-read');
  await ready();
  await capture('capture-diagram');
  await accept();
  check(doc().nodes.length === 5 && doc().edges.length === 5 && state().activePage !== initial, '模型连线');
  const pair = [...new Set([doc().edges[0].from[0], doc().edges[0].to[0]])];
  window.post('select', { ids: pair });
  await wait(() => state().selected.length === 2, '选择模板对象');
  act('plugins', '#bar');
  dialog('packStudio');
  input('#studio-name', '双节点模型');
  await capture('capture-pack');
  click('[data-studio="install"]');
  await wait(() => state().installed.length && q('[data-tile][aria-label="双节点模型"]'), '组件库');
  const add = () => changed('插入自制模板', () => click('[data-tile][aria-label="双节点模型"]'));
  await add();
  await add();
  check(doc().nodes.length === 9 && doc().edges.length === 7, '独立模板连线');
  await undo();
  await undo();
  open('equation');
  const formula = String.raw`\mathcal{L}=\frac{1}{N}\sum_{i=1}^{N}\left\|y_i-\hat y_i\right\|_2^2`;
  input('#tex-source', formula);
  await wait(() => q('#tex-add:enabled') && q('#tex-preview path'), '公式预览');
  await capture('capture-tex');
  await changed('公式入图', () => click('#tex-add'));
  const n = doc().nodes.find((n) => n.params.tex);
  check(n?.params.text === formula && n.params.tex.paths.length > 4, '保存矢量与源式');
  await capture('capture-result');
  open('preflight');
  await wait(() => q('#sci-paths')?.textContent.includes('转曲公式 1 项'), '公式计数');
  dialog('close');
  signal('view-min');
  await wait(() => innerWidth === 830, '最小窗口');
  for (const key of ['journal', 'palette', 'aiDraw', 'preflight', 'equation', 'importFigure']) {
    open(key);
    const dlg = q('#dialog');
    check(
      dlg.scrollWidth <= dlg.clientWidth + 1 &&
        q('#dialog .foot').getBoundingClientRect().bottom <= innerHeight,
      '小窗口溢出 ' + key,
    );
    dialog('close');
  }
  signal('publication-ok');
})().catch((e) => window.post('__qa', { stage: 'failed', error: String(e) + ' ' + e.stack }));
