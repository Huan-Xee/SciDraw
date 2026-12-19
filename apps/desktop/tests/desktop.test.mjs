// Exercise the production UI without a GUI. The actual WebKit drag geometry
// and the Rust dispatcher are exercised by Tests/tauri-ui.js in the app.
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { setTimeout as delay } from 'node:timers/promises';
import { runInContext } from 'node:vm';
import { JSDOM } from 'jsdom';
import { emit } from '@tauri-apps/api/event';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';

const dist = new URL('../dist/', import.meta.url);
const read = (file) => readFileSync(new URL(file, dist), 'utf8');
const readShared = (file) => readFileSync(new URL('../../../Web/' + file, import.meta.url), 'utf8');
async function until(predicate) {
  for (let i = 0; i < 100; i++) {
    if (predicate()) return;
    await delay(10);
  }
  assert.fail('Missing UI change: ' + predicate + ' ' + document.querySelector('.startup')?.textContent);
}

test('only Rust graphics and the DOM bindings enter the desktop build', () => {
  const files = JSON.parse(read('editor/manifest.json'));
  assert.deepEqual(files,['paper-prompt.js','grid-view.js','interaction.js','workspace.js','arrange.js','equations.js','packstudio.js','composition.js','studio.js']);
  assert.equal(read('editor/paper-prompt.js'),readShared('paper-prompt.js'));
  const module = new WebAssembly.Module(readFileSync(new URL('editor/scidraw_canvas.wasm',dist)));
  assert.deepEqual(WebAssembly.Module.imports(module),[]);
  for (const name of ['geometry.js','document.js','grid.js','alignment.js','library.js','shape-data.js','common-shapes.js']) {
    assert.throws(()=>read('editor/'+name),{code:'ENOENT'});
  }
});

function createEditor(t, html) {
  const dom = new JSDOM(html, { runScripts: 'outside-only', url: 'https://tauri.localhost/' });
  const { window } = dom,
    { document } = window;
  const q = (selector) => document.querySelector(selector);
  const click = (selector) => q(selector).click();
  const ui = (code) => runInContext(code, dom.getInternalVMContext());
  t.after(() => dom.window.close());
  window.fetch = async (name) => {
    assert.equal(name, '/editor/scidraw_canvas.wasm');
    return new Response(readFileSync(new URL(name.slice(1),dist)));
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
    catalog: window.scidrawGraphics ? window.scidrawGraphics('catalog',[]) : ui('G.catalog([])'),
    snapEnabled: true,
    gridPrefs: { step: 5, rulers: true, visible: true, snap: false },
    shapePrefs: { favorites: [], recent: [] },
    enabled: false,
    filename: '',
    dirty: false,
    undo: false,
    redo: false,
  });
  return { window, document, ui, q, click, snapshot };
}

test('Swift WebKit keeps its own handshake, toolbar, file commands and prompt', (t) => {
  const { window, document, ui, q, click, snapshot } = createEditor(t, readShared('index.html'));
  const messages = [];
  window.webkit = { messageHandlers: { host: { postMessage: (message) => messages.push(message) } } };
  for (const script of document.scripts) ui(readShared(script.getAttribute('src')));
  assert.deepEqual(
    messages.map((m) => m.action),
    ['ready'],
  );
  window.receive('reset', snapshot());
  assert.equal(q('.filename').textContent, '论文 <图 2>');
  assert.ok(q('#canvas').hasAttribute('viewBox'));
  window.receive('tick', { ...snapshot(), dirty: true });
  assert.equal(q('footer [data-action=save]').textContent, '● 未保存');
  for (const action of ['open', 'save', 'saveAs']) {
    click('.brand');
    click('#menu [data-action=' + action + ']');
  }
  click('#bar [data-action=plugins]');
  click('[data-action=copyPaperPrompt]');
  assert.deepEqual(
    messages.map((m) => m.action),
    ['ready', 'open', 'save', 'saveAs', 'copyPaperPrompt'],
  );
  assert.equal(messages.at(-1).text, q('#paper-prompt').textContent);
});

test('mounted desktop listens before ready, keeps controls in sync and serializes native actions', async (t) => {
  const { window, document, ui, q, click, snapshot } = createEditor(t, read('index.html'));
  globalThis.window = window;
  globalThis.document = document;
  t.after(() => {
    clearMocks();
    delete globalThis.window;
    delete globalThis.document;
  });
  document.head.appendChild = (script) => {
    ui(read('editor/' + script.src.split('/').pop()));
    script.onload();
    return script;
  };
  const commands = [];
  const send = (kind, data) => emit('scidraw:event', { kind, data });
  mockIPC(
    async (cmd, { message }) => {
      assert.equal(cmd, 'dispatch');
      commands.push(message.action);
      switch (message.action) {
        case 'ready':
          return send('reset', snapshot());
        case 'snap':
          return send('snapSetting', message.enabled);
        case 'gridPrefs':
          return send('gridSetting', { ...window.snapshot.gridPrefs, ...message });
        case 'save':
          await delay(20);
          commands.push('save-completed');
          throw new Error('模拟写入失败');
        case 'copyPaperPrompt':
          assert.ok(message.text.includes('图 2b、图 4'));
          assert.ok(message.text.includes('checksums.json'));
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
  assert.ok(ui('ShapeLibrary.items.length') >= 11192);
  assert.ok(q('#query'));
  assert.ok(q('#bar [data-action=undo]').disabled);
  const canvas = q('#canvas');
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
  await send('checks', { issues: [], export: true, revision: 1 });
  assert.equal(q('#format').value, 'pdf');
  assert.equal(q('#ppi').value, '600');
  await send('exported', '图2.pdf');
  assert.equal(q('#dialog').open, false);
  assert.equal(q('#toast').textContent, '已导出 图2.pdf');
});
