// Exercise the production UI without a GUI. The actual WebKit drag geometry
// and the Rust dispatcher are exercised by Tests/tauri-ui.js in the app.
import { strict as assert } from 'node:assert';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { setTimeout as delay } from 'node:timers/promises';
import { JSDOM } from 'jsdom';
import { emit } from '@tauri-apps/api/event';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';

const dist = new URL('../dist/', import.meta.url);
const read = (file) => readFileSync(new URL(file, dist), 'utf8');
async function until(predicate) {
  for (let i = 0; i < 100; i++) {
    if (predicate()) return;
    await delay(10);
  }
  assert.fail('Missing UI change: ' + predicate + ' ' + document.querySelector('.startup')?.textContent);
}

test('only Rust graphics and the DOM bindings enter the desktop build', () => {
  assert.deepEqual(readdirSync(new URL('editor/', dist)).sort(), ['scidraw_canvas.wasm', 'tex-svg.js']);
  assert.deepEqual(
    readdirSync(new URL('../src/editor', import.meta.url)).filter((name) => /\.[mc]?jsx?$/.test(name)),
    [],
  );
  const module = new WebAssembly.Module(readFileSync(new URL('editor/scidraw_canvas.wasm', dist)));
  assert.deepEqual(WebAssembly.Module.imports(module), []);
  for (const name of [
    'geometry.js',
    'document.js',
    'grid.js',
    'alignment.js',
    'library.js',
    'shape-data.js',
    'common-shapes.js',
  ]) {
    assert.throws(() => read('editor/' + name), { code: 'ENOENT' });
  }
});

function createEditor(t, html) {
  const dom = new JSDOM(html, { runScripts: 'outside-only', url: 'https://tauri.localhost/' });
  const { window } = dom,
    { document } = window;
  const q = (selector) => document.querySelector(selector);
  const click = (selector) => q(selector).click();
  t.after(() => dom.window.close());
  window.fetch = async (name) => {
    assert.equal(name, '/editor/scidraw_canvas.wasm');
    return new Response(readFileSync(new URL(name.slice(1), dist)));
  };
  window.innerWidth = 1440;
  window.ResizeObserver = class {
    observe() {}
  };
  window.IntersectionObserver = class {
    observe() {}
    disconnect() {}
  };
  window.HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  window.HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new window.Event('close'));
  };
  const snapshot = () => ({
    doc: {
      title: '论文 <图 2>',
      revision: 1,
      boards: [{ widthMm: 156, heightMm: 96 }],
      nodes: [],
      edges: [],
      order: [],
    },
    selected: [],
    pending: [],
    access: [],
    proposals: [],
    events: [],
    installed: [],
    catalog: window.scidrawGraphics('catalog', []),
    snapEnabled: true,
    gridPrefs: { step: 5, rulers: true, visible: true, snap: false },
    shapePrefs: { favorites: [], recent: [] },
    enabled: false,
    filename: '',
    dirty: false,
    undo: false,
    redo: false,
  });
  return { window, document, q, click, snapshot };
}

test('mounted desktop listens before ready, keeps controls in sync and serializes native actions', async (t) => {
  const { window, document, q, click, snapshot } = createEditor(t, read('index.html'));
  t.after(clearMocks);
  const globals = [
    'window',
    'document',
    'innerWidth',
    'innerHeight',
    'ResizeObserver',
    'IntersectionObserver',
    'HTMLElement',
    'HTMLDialogElement',
    'HTMLInputElement',
    'HTMLSelectElement',
    'Element',
    'SVGElement',
    'Event',
    'Node',
    'requestAnimationFrame',
  ];
  window.requestAnimationFrame = (cb) => window.setTimeout(cb, 0);
  for (const name of globals) {
    const before = Object.getOwnPropertyDescriptor(globalThis, name);
    Object.defineProperty(globalThis, name, { configurable: true, writable: true, value: window[name] });
    t.after(() => (before ? Object.defineProperty(globalThis, name, before) : delete globalThis[name]));
  }
  const commands = [];
  const guides = [];
  const updateChecks = [];
  const updateChoices = [];
  const send = (kind, data) => emit('scidraw:event', { kind, data });
  mockIPC(
    async (cmd, args) => {
      if (cmd === 'check_update') {
        updateChecks.push(args);
        if (updateChecks.length === 1) throw new Error('offline');
        return '1.10.0';
      }
      if (cmd === 'update_choice') {
        updateChoices.push(args);
        if (updateChoices.length === 1) throw new Error('preferences unavailable');
        return;
      }
      const { message } = args;
      assert.equal(cmd, 'dispatch');
      commands.push(message.action);
      switch (message.action) {
        case 'ready':
          return send('reset', snapshot());
        case 'snap':
          return send('snapSetting', message.enabled);
        case 'gridPrefs':
          return send('gridSetting', { ...window.snapshot.gridPrefs, ...message });
        case 'language':
          return send('languageSetting', message.language);
        case 'save':
          await delay(20);
          commands.push('save-completed');
          throw new Error('模拟写入失败');
        case 'copyPaperPrompt':
          if (message.kind === 'drawing') {
            guides.push(message.text);
            return send('toast', '已复制绘图指引，请粘贴到 AI 对话中');
          }
          assert.ok(message.text.includes('图 2b、图 4'));
          assert.ok(message.text.includes('checksums.json'));
          assert.equal(message.text, q('#paper-prompt').textContent);
          return send('toast', '提示词已复制');
      }
    },
    { shouldMockEvents: true },
  );
  const entry = q('script[type=module]').getAttribute('src').slice(1);
  await import(new URL(entry, dist));
  await until(() => q('#canvas')?.hasAttribute('viewBox'));
  assert.deepEqual(commands, ['ready']);
  assert.equal(q('.filename').textContent, '论文 <图 2>');
  assert.equal(
    window.scidrawGraphics('ShapeLibrary.groups').reduce((n, group) => n + group[2], 0),
    12751,
  );
  assert.ok(q('#query'));
  assert.ok(q('#bar [data-action=undo]').disabled);
  const canvas = q('#canvas');
  const originalDoc = window.snapshot.doc;
  const delta = {
    revision: 1,
    selected: [],
    pending: [],
    access: [],
    enabled: false,
    statuses: [],
    selectionVersion: 2,
  };
  await send('selectionDelta', delta);
  assert.equal(window.snapshot.doc, originalDoc);
  assert.equal(window.snapshot.selectionVersion, 2);
  await send('selectionDelta', { ...delta, revision: 3 });
  await until(() => commands.at(-1) === 'syncState');
  assert.equal(window.snapshot.doc, originalDoc);
  click('[data-action=hand]');
  assert.ok(q('#desk.hand'));
  click('[data-action=snap]');
  click('[data-action=gridSnap]');
  await until(() => !window.snapshot.snapEnabled && window.snapshot.gridPrefs.snap);
  assert.equal(q('[data-action=snap]').getAttribute('aria-checked'), 'false');
  assert.equal(q('[data-action=gridSnap]').getAttribute('aria-checked'), 'true');
  assert.equal(q('#grid-step').value, '5');
  assert.equal(q('#ruler-x').hidden, false);
  click('.brand');
  assert.equal(q('#menu').hidden, false);
  click('#menu [data-action=save]');
  click('#menu [data-action=saveAs]');
  click('#menu [data-action=open]');
  await until(() => commands.includes('open'));
  assert.deepEqual(commands.slice(-4), ['save', 'save-completed', 'saveAs', 'open']);
  assert.equal(q('#toast').textContent, '模拟写入失败');
  async function tryGuide(code) {
    const before = JSON.stringify(window.snapshot);
    const start = commands.length;
    const source = read('../src/editor/drawing-guide.' + code + '.txt').trim();
    await send('command', 'agent');
    await until(() => q('#drawing-guide'));
    assert.equal(q('#drawing-guide').textContent, source);
    click('.drawing-example summary');
    assert.equal(q('.drawing-example').open, true);
    const image = q('.drawing-example img');
    assert.match(image.src, /^https:\/\/tauri\.localhost\/assets\/structure-85\./);
    assert.equal(read(new URL(image.src).pathname.slice(1)), read('../src/editor/structure-85.' + code + '.svg'));
    assert.match(image.alt, /14–25/);
    assert.equal(q('[data-action=structureSample]').textContent,
      code === 'zh-CN' ? '用此示例新建图稿' : 'Start a new drawing from this example');
    click('.drawing-guide [data-action=copyDrawingGuide]:not([data-example])');
    click('.drawing-guide [data-example=purpose]');
    click('.drawing-guide [data-example=sketch]');
    await until(() => guides.length === 3);
    const [guide, purpose, sketch] = guides.splice(0);
    assert.equal(guide, source);
    const [first, facts, ask] = purpose.split('\n\n');
    assert.equal(first, guide);
    assert.match(facts, /14–25/);
    assert.match(ask, /项目框架图|project overview/);
    assert.ok(sketch.startsWith(guide + '\n\n' + facts + '\n\n'));
    assert.match(sketch, /结构草图。$|sketch the structure\.$/);
    assert.doesNotMatch(purpose + sketch, /论文 <图 2>|scidrawpack|mcpServers/);
    assert.deepEqual(commands.slice(start), Array(3).fill('copyPaperPrompt'));
    assert.equal(JSON.stringify(window.snapshot), before);
    click('dialog [data-action=close]');
  }
  await tryGuide('zh-CN');
  click('#bar [data-action=plugins]');
  const figures = q('#paper-figures');
  figures.value = '图 2b、图 4';
  figures.dispatchEvent(new window.Event('input', { bubbles: true }));
  click('[data-action=copyPaperPrompt]');
  await until(() => q('#problem').textContent === '提示词已复制');
  click('dialog [data-action=close]');
  await send('state', { ...snapshot(), dirty: true, undo: true, enabled: true });
  assert.ok(!q('#bar [data-action=undo]').disabled);
  assert.equal(q('footer [data-action=save]').textContent, '● 未保存');
  assert.ok(q('footer [data-action=off]'));
  assert.equal(q('#canvas'), canvas);
  await send('command', 'export');
  await until(() => commands.at(-1) === 'check');
  await send('checks', {
    issues: [],
    export: true,
    revision: 1,
    png: [
      { ppi: 600, width: 7016, height: 9921, allowed: false, bytes: 278422944 },
      { ppi: 300, width: 3508, height: 4961, allowed: true, bytes: 69612752 },
    ],
  });
  assert.equal(q('#format').value, 'pdf');
  assert.equal(q('#ppi').value, '600');
  for (const [selector, value, disabled] of [
    ['#format', 'png', true],
    ['#ppi', '300', false],
    ['#ppi', '600', true],
    ['#format', 'pdf', false],
  ]) {
    q(selector).value = value;
    q(selector).dispatchEvent(new window.Event('change', { bubbles: true }));
    assert.equal(q('#dialog [data-action=write]').disabled, disabled);
    if (disabled) assert.match(q('#png-summary').textContent, /超/);
    if (value === '300') assert.match(q('#png-summary').textContent, /3508 × 4961/);
  }
  await send('exported', '图2.pdf');
  assert.equal(q('#dialog').open, false);
  assert.equal(q('#toast').textContent, '已导出 图2.pdf');

  // An offline launch must stay silent. A later offer waits for active edits
  // and for existing dialogs. A failed write leaves the choice available.
  const beforeUpdate = JSON.stringify(window.snapshot);
  await send('checkUpdate', null);
  await until(() => updateChecks.length === 1);
  await delay(20);
  assert.equal(q('#toast').textContent, '已导出 图2.pdf');
  assert.equal(q('#update-dialog'), null);
  q('#query').focus();
  await send('checkUpdate', null);
  await until(() => q('#update-dialog'));
  assert.equal(document.activeElement, q('#query'));
  assert.equal(q('#update-dialog').open, false);
  q('#dialog').showModal();
  q('#query').blur();
  await delay(450);
  assert.equal(q('#update-dialog').open, false);
  q('#dialog').close();
  await until(() => q('#update-dialog[open]'));
  assert.match(q('#update-title').textContent, /1\.10\.0/);
  click('[data-update=skip]');
  await until(() => q('#update-dialog [role=alert]'));
  assert.equal(q('#update-dialog').open, true);
  click('[data-update=skip]');
  await until(() => !q('#update-dialog'));
  assert.equal(updateChecks.length, 2);
  assert.equal(updateChoices.length, 2);
  for (const args of updateChecks) {
    assert.equal(args.manual, false);
    assert.match(args.today, /^\d{4}-\d\d-\d\d$/);
  }
  for (const args of updateChoices) {
    assert.equal(args.version, '1.10.0');
    assert.equal(args.choice, 'skip');
  }
  assert.equal(JSON.stringify(window.snapshot), beforeUpdate);

  // Plugin authors can use arbitrary category labels, including Object keys.
  const catalog = snapshot().catalog;
  const size = catalog.length;
  await send('state', {
    ...snapshot(),
    catalog: [...catalog, { ...catalog[0], type: 'custom.test', label: '用户组件', group: 'constructor' }],
  });
  await until(() => window.snapshot.catalog.length === size + 1);
  const category = q('#library-group');
  category.value = 'constructor';
  category.dispatchEvent(new window.Event('change', { bubbles: true }));
  assert.ok(q('#tiles [data-tile="custom.test"]'));
  assert.equal(q('#tiles [data-tile]').getAttribute('aria-label'), '用户组件');

  // Drive the built chunks through the same IPC handshake used by the native menus.
  const picker = q('#ui-language');
  const artwork = window.snapshot.doc;
  assert.equal(picker.options.length, 7);
  for (const [lang, label] of Object.entries({
    en: 'Smart guides',
    fr: 'Repères actifs',
    ja: 'スマートガイド',
    de: 'Intelligente Hilfslinien',
    es: 'Guías inteligentes',
    'zh-Hant': '智慧對齊',
    'zh-CN': '智能对齐',
  })) {
    picker.value = lang;
    picker.dispatchEvent(new window.Event('change', { bubbles: true }));
    await until(() => document.documentElement.lang === lang && picker.value === lang);
    assert.equal(q('[data-action="snap"]').textContent, label);
    assert.equal(q('[data-action="gridSnap"]').getAttribute('aria-checked'), 'false');
    assert.equal(q('#tiles [data-tile="custom.test"]').getAttribute('aria-label'), '用户组件');
    assert.equal(q('.filename').textContent, artwork.title);
    assert.equal(q('#canvas'), canvas);
    assert.equal(window.snapshot.doc, artwork);
    if (lang === 'en') await tryGuide('en');
  }
});
