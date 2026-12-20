'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const { createRequire } = require('node:module');
const { JSDOM } = createRequire(path.join(__dirname, '../apps/desktop/package.json'))('jsdom');
const { call } = require('./canvas-runtime.cjs');
const { createTypesetter } = require('../apps/desktop/src/editor/tex.ts');
const { openEquation } = require('../apps/desktop/src/editor/equation-dialog.ts');

function setup(t) {
  const dom = new JSDOM('<!doctype html><html><body></body></html>', {
    url: 'https://tauri.localhost/',
    runScripts: 'outside-only',
  });
  const window = dom.window;
  t.after(() => window.close());
  const js = (p) => fs.readFileSync(path.join(__dirname, '..', p), 'utf8');
  const insert = window.document.head.appendChild.bind(window.document.head);
  const scripts = [];
  window.document.head.appendChild = (node) => {
    const added = insert(node);
    if (node.localName === 'script') {
      scripts.push(node.src);
      assert.equal(node.src, 'https://tauri.localhost/editor/tex-svg.js');
      window.eval(js('resources/mathjax/tex-svg.js'));
      node.onload();
    }
    return added;
  };
  const params = createTypesetter(call, window);
  assert.equal(scripts.length, 0);
  return { window, scripts, params };
}

const examples = [
  String.raw`\alpha+\beta=\gamma`,
  String.raw`\bar{x}=\frac{1}{n}\sum_{i=1}^n x_i`,
  String.raw`\sqrt{\frac{a^2+\sqrt{b}}{1+\tan^2(\phi)}}`,
  String.raw`\int_0^\infty e^{-x^2}\,\mathrm{d}x=\frac{\sqrt{\pi}}2`,
  String.raw`\begin{bmatrix}a & b \\ c & d\end{bmatrix}`,
  String.raw`f(x)=\begin{cases}x^2 & x\geq 0 \\ -x & x<0\end{cases}`,
  String.raw`\begin{aligned}y &= ax+b \\ z &= cy+d\end{aligned}`,
  String.raw`\begin{alignedat}{2}y &= ax+b &\qquad z &= cy+d\end{alignedat}`,
  String.raw`\[\lim_{n\to\infty}\left(1+\frac1n\right)^n=e\]`,
  String.raw`\underbrace{\overline{x}+\hat y+\vec{z}}_{u}=\boxed{a+b}`,
  String.raw`\begin{array}{c|c}\hline a&b \\ \hline c&d\end{array}`,
  String.raw`\mathbb{R} \,\subset\,\mathbb{C},\quad \mathbf{A}^\top \mathbf{A}`,
  String.raw`\begin{pmatrix} 1 & 0 & 0 \\ 0 & 1 & 0 \\ 0 & 0 & 1 \end{pmatrix}`,
];
test('本地 LaTeX 数学公式懒加载，复杂表达式保存版本、路径、尺寸、基线与可编辑源式', async (t) => {
  const { scripts, params } = setup(t);
  const item = call('catalog', []).find((c) => c.type === 'core.math');
  const board = { id: 'b1', widthMm: 156, heightMm: 96 };
  for (const source of examples) {
    const data = await params(source).catch((e) => {
      throw new Error(source + '\n' + e.message);
    });
    assert.equal(data.text, source);
    assert.equal(data.tex.engine, 'MathJax 3.2.2');
    assert.ok(Number.isFinite(data.tex.baseline) && data.tex.width > 0 && data.tex.height > 0);
    assert.ok(data.tex.paths.length > 1);
    const plan = call('tex.operations', data, null, { board, size: 10 });
    const node = call('makeNode', item, [10, 10], data, 'n1', board.id);
    assert.deepEqual(
      plan.ops.map((op) => op.op),
      ['node.create', 'node.resize', 'style.patch'],
    );
    Object.assign(node.frameMm, plan.ops[1].patch);
    node.overrides = { ink: '#123456', size: 10 };
    const parts = call('nodeParts', node);
    assert.equal(parts.length, data.tex.paths.length + data.tex.labels.length);
    for (const part of parts) {
      assert.equal(part.fill, '#123456');
      assert.equal(part.id, 'n1');
      if (part.kind === 'path') assert.match(part.d, /^M[MLQCZ0-9 .-]+$/);
    }
    const doc = { boards: [board], nodes: [node], edges: [], order: ['n1'] };
    assert.deepEqual(call('scene', doc).parts, parts);
    const svg = call('art.draw', doc, [], 4, false, null).markup;
    assert.match(svg, /<path d=/);
    assert.doesNotMatch(svg, /NaN|Infinity|<script|<use |href=/);
    assert.ok(svg.includes(parts[0].d));
  }
  assert.equal(scripts.length, 1);
});

test('LaTeX 拒绝无效公式、外部资源、宏和超限输入，失败后仍可继续排版', async (t) => {
  const { params } = setup(t);
  for (const invalid of [
    '',
    String.raw`\require{physics}`,
    String.raw`\href{https://example.org/}{x}`,
    String.raw`\newcommand{\a}{\a}`,
    String.raw`\unknown{a}`,
    String.raw`\frac{a}`,
    String.raw`a_{1`,
    String.raw`\begin{matrix}a&b\end{cases}`,
    'x'.repeat(2049),
  ])
    await assert.rejects(params(invalid), undefined, invalid);
  await assert.rejects(params(String.raw`\begin{alignat}{33}y &= x\end{alignat}`), /1 至 32/);
  await assert.rejects(params(String.raw`\begin{xalignat*}{45}y &= x\end{xalignat*}`), /1 至 32/);
  const good = await params('x^2');
  const bad = structuredClone(good);
  bad.tex.paths[0] = 'M0 0L1 1Z"/><script>';
  assert.throws(() => call('validateParams', { type: 'core.math', params: bad }));
  assert.throws(() =>
    call('tex.operations', good, null, { board: { widthMm: 0.5, heightMm: 0.5 }, size: 8 }),
  );
  assert.equal((await params('x^2')).tex.paths[0], good.tex.paths[0]);
});

test('公式编辑器提供本地片段，非法输入禁用提交，编辑保留对象并支持原位改字号', async (t) => {
  const { window: w, scripts, params } = setup(t);
  const board = { id: 'b1', widthMm: 156, heightMm: 96 };
  const doc = { documentId: 'd1', revision: 3, boards: [board], nodes: [], edges: [], order: [] };
  const changes = [];
  const dlg = w.document.createElement('dialog');
  dlg.id = 'dialog';
  w.document.body.appendChild(dlg);
  dlg.close = () => {
    dlg.open = false;
    dlg.dispatchEvent(new w.Event('close'));
  };
  const $ = (selector) => w.document.querySelector(selector);
  const host = {
    dlg,
    graphics: call,
    params,
    activePage: () => board.id,
    current: () => doc,
    paper: () => board,
    show(_type, _title, body, footer) {
      dlg.open = true;
      dlg.innerHTML = body + '<div id="problem"></div>' + footer;
    },
    cancel: () => '',
    edit: (ops) => changes.push(ops),
    tip: () => {},
  };
  async function waitFor(predicate) {
    const deadline = Date.now() + 4000;
    while (!predicate()) {
      assert.ok(Date.now() < deadline, '未显示公式预览 ' + $('#problem')?.textContent);
      await new Promise((resolve) => setTimeout(resolve, 20));
    }
  }
  openEquation(host);
  await waitFor(() => !$('#tex-add').disabled);
  assert.ok($('#tex-preview svg path'));
  const input = $('#tex-source');
  input.value = String.raw`\frac{x}`;
  input.dispatchEvent(new w.Event('input'));
  await waitFor(() => $('#problem').textContent);
  assert.ok($('#tex-add').disabled);
  input.select();
  $('[data-formula="4"]').click();
  await waitFor(() => !$('#tex-add').disabled);
  assert.match(input.value, /bmatrix/);
  $('#tex-add').click();
  assert.equal(changes.length, 1);
  const [create, resize] = changes[0];
  const item = call('catalog', []).find((c) => c.type === 'core.math');
  const n = call('makeNode', item, create.atMm, create.params, 'n1', board.id);
  Object.assign(n.frameMm, resize.patch);
  doc.nodes.push(n);
  doc.order.push(n.id);
  doc.revision++;
  openEquation(host, n);
  await waitFor(() => $('#tex-preview svg'));
  assert.equal($('#tex-source').value, create.params.text);
  assert.ok($('#tex-add').disabled);
  $('#tex-size').value = '12';
  $('#tex-size').dispatchEvent(new w.Event('input'));
  await waitFor(() => !$('#tex-add').disabled);
  $('#tex-add').click();
  assert.equal(changes.length, 2);
  assert.ok(changes[1].every((op) => op.id === 'n1'));
  assert.equal(changes[1].find((op) => op.op === 'style.patch').patch.size, 12);
  assert.equal(scripts.length, 1);
});
