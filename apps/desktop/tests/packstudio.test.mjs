import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { JSDOM } from 'jsdom';

const source = readFileSync(new URL('../editor/packstudio.js', import.meta.url), 'utf8');

function studio(t, ids = ['a', 'b', 'outside']) {
  const dom = new JSDOM('<dialog id="dialog"></dialog>', { runScripts: 'outside-only' });
  t.after(() => dom.window.close());
  const { window } = dom;
  const $ = (selector) => window.document.querySelector(selector);
  const dlg = $('#dialog');
  const messages = [];
  const previews = [];
  const doc = {
    documentId: 'paper',
    revision: 14,
    boards: [{ id: 'sheet' }],
    nodes: [{ id: 'a' }, { id: 'b', snapshot: {} }, { id: 'c', name: 'private' }],
    edges: [
      { id: 'link', from: ['a', 'out'], to: ['b', 'in'] },
      { id: 'outside', from: ['b', 'out'], to: ['c', 'in'] },
    ],
    order: ['b', 'c', 'a'],
  };
  const state = {
    doc,
    activePage: 'sheet',
    selected: ids,
    catalog: [
      { kind: 'template', definition: { category: '分析"><script>bad()</script>' } },
      { kind: 'template', definition: { category: '实验' } },
      { kind: 'component' },
    ],
  };
  Object.assign(window, {
    $,
    dlg,
    state,
    current: () => state.doc,
    esc: (s) => s.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;'),
    icon: () => '',
    button: (action, title) => `<button data-action="${action}">${title}</button>`,
    cancel: () => '<button>取消</button>',
    show: (_, title, body, actions) => {
      dlg.innerHTML = `<h2>${title}</h2>${body}<p id="problem"></p>${actions}`;
    },
    candidate: (value) => {
      previews.push(value);
      return '<svg></svg>';
    },
    tip: (text) => ($('#problem').textContent = text),
    post: (action, fields) => messages.push(JSON.parse(JSON.stringify({ action, ...fields }))),
  });
  window.eval(source);
  const api = window.SciPackStudio;
  api.open();
  return { $, doc, state, api, messages, previews };
}

test('only the selected shapes and their internal connectors appear in the pack preview', (t) => {
  const { $, api, previews } = studio(t);
  assert.match(api.launchButton(), /data-action="packStudio"/);
  assert.equal(previews.length, 1);
  assert.equal(JSON.stringify(previews[0].nodes), '[{"id":"a"},{"id":"b","snapshot":{}}]');
  assert.equal(JSON.stringify(previews[0].order), '["b","a"]');
  assert.equal(previews[0].edges.length, 1);
  assert.equal(previews[0].edges[0].id, 'link');
  assert.match($('figcaption').textContent, /2 个图形 · 1 条内部连线 · 1 个插件快照/);
  assert.equal($('script'), null);
  assert.equal($('#studio-categories').options.length, 3);
  assert.equal($('#studio-license').value, 'LicenseRef-SciDraw-Personal');
});

test('export and local install use separate native actions with metadata and selection tokens only', (t) => {
  const { $, messages } = studio(t);
  const install = $('[data-studio="install"]');
  install.click();
  assert.match($('#problem').textContent, /模板名称/);
  assert.equal(messages.length, 0);
  $('#studio-name').value = '  对照组  ';
  $('#studio-category').value = 'recent';
  install.click();
  assert.equal(messages.length, 0);
  $('#studio-category').value = '实验';
  $('#studio-author').value = 'A';
  $('#studio-tags').value = '测量，分组；测量,标签  模板';
  $('#studio-license').value = 'LicenseRef-SciDraw-Team';
  $('[data-studio="export"]').click();
  install.click();
  const fields = {
    action: 'createTemplate',
    spec: {
      name: '对照组',
      category: '实验',
      author: 'A',
      license: 'LicenseRef-SciDraw-Team',
      tags: ['测量', '分组', '标签', '模板'],
    },
    ids: ['a', 'b', 'outside'],
    pageId: 'sheet',
    revision: 14,
  };
  assert.deepEqual(messages, [
    { ...fields, mode: 'export' },
    { ...fields, mode: 'install' },
  ]);
});

test('a stale dialog and an edge-only selection never submit a package', (t) => {
  const { $, api, doc, state, messages } = studio(t);
  for (const change of [
    () => doc.revision++,
    () => (state.activePage = 'another'),
    () => (state.selected = ['b']),
    () => (doc.documentId = 'another'),
  ]) {
    api.open();
    $('#studio-name').value = '测试';
    change();
    $('[data-studio="install"]').click();
    assert.match($('#problem').textContent, /选区已变化/);
  }
  state.selected = ['outside'];
  api.open();
  assert.equal($('[data-studio]'), null);
  assert.match($('#dialog').textContent, /先在画板上选中/);
  assert.equal(messages.length, 0);
});
