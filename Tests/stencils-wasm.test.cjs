'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { call } = require('./canvas-runtime.cjs');

// Feed the WASM renderer the exact same JSON records as a native snapshot.
const sources = ['common', 'diagram'].flatMap((name) =>
  fs
    .readFileSync(path.join(__dirname, `../packages/shapes/${name}.json`), 'utf8')
    .split('\n')
    .filter((line) => line.startsWith('["'))
    .map((line) => line.replace(/,$/, '')),
);
const key = (raw) => 'core.lib-' + JSON.parse(raw)[0];
const sync = (delta) => call('ShapeLibrary.sync', delta);

test('精简索引逐项保留图库检索字段，画板只保留本次需要的矢量路径', () => {
  assert.equal(sources.length, 12751);
  const common = JSON.parse(fs.readFileSync(path.join(__dirname, '../packages/shapes/common.json'), 'utf8'));
  assert.deepEqual(call('ShapeLibrary.commonLabels'), common.map((row) => row[1]));
  assert.equal(sync({ reset: true }), 0);
  for (let i = 0; i < sources.length;) {
    const page = call('ShapeLibrary.labels', i);
    assert.ok(page.length && page.length <= 256);
    assert.deepEqual(
      page,
      sources.slice(i, i + page.length).map((raw) => JSON.parse(raw).slice(0, 7)),
    );
    i += page.length;
  }
  assert.deepEqual(call('ShapeLibrary.labels', sources.length), []);
  let drop = [];
  for (let i = 0; i < sources.length; i += 32) {
    const add = sources.slice(i, i + 32);
    assert.equal(sync({ drop, add }), add.length);
    assert.match(call('ShapeLibrary.thumb', key(add[0])), /^<svg/);
    if (drop.length) assert.throws(() => call('ShapeLibrary.thumb', drop[0]), /未载入/);
    drop = add.map(key);
  }
  assert.equal(sync({ drop }), 0);
});

test('换图、撤销与候选预览能恢复按需加载的图形，错误增量不清空已有路径', () => {
  const shape = sources[0],
    extra = sources.at(-1);
  const c = call('ShapeLibrary.get', key(shape));
  const node = call('makeNode', c, [10, 10], {}, 'first', 'b1');
  const board = { id: 'b1', widthMm: 120, heightMm: 80 };
  const doc = { boards: [board], nodes: [node], edges: [], order: ['first'] };
  assert.equal(sync({ reset: true, add: [shape] }), 1);
  const first = call('art.draw', doc, ['first'], 4, false, null);
  assert.match(first.markup, /data-id="first"/);
  assert.equal(sync({ add: [extra] }), 2);
  assert.throws(() => sync({ reset: true, add: ['["unknown"]'] }), /未知图形/);
  assert.match(call('art.candidate', doc), /<path/);
  assert.equal(sync({ drop: [key(shape)] }), 1);
  assert.throws(() => call('art.candidate', doc), /未载入/);
  assert.equal(sync({ reset: true, add: [shape] }), 1);
  assert.deepEqual(call('art.draw', doc, ['first'], 4, false, null), first);
  assert.equal(sync({ reset: true }), 0);
});

test('目录顺序、卡片名称和中英文检索排名与原图库一致', () => {
  const fold = (s) =>
    s
      .normalize('NFKC')
      .toLowerCase()
      .replace(/[\s_.\-/]+/g, '');
  const records = sources.map((row) => JSON.parse(row).slice(0, 7));
  const groups = call('ShapeLibrary.groups').flatMap(([group, source, count]) =>
    Array(count).fill([group, source]),
  );
  assert.deepEqual(
    groups,
    records.map((r) => r.slice(2, 4)),
  );
  for (let start = 0; start < records.length; start += 32) {
    const expected = records
      .slice(start, start + 32)
      .map(([slug, label]) => ({ type: 'core.lib-' + slug, label }));
    assert.deepEqual(
      call(
        'ShapeLibrary.cards',
        expected.map((_, i) => start + i),
      ),
      expected,
    );
  }
  const search = records.map(([slug, label, group, source, tags]) => {
    const inputs = [label, 'core.lib-' + slug, source, group, ...tags.split(/\s+/)];
    const words = inputs.join(' ');
    assert.equal(words.normalize('NFKC'), words);
    return [fold(label), fold(words)];
  });
  for (const query of [
    '电阻',
    '菱形',
    '网络 网关',
    'ＲｅＣｔ',
    'ＧＡＴＥ',
    'core.lib-d-',
    'UML',
    'cloud',
    'box',
    '4',
    '__未找到__',
  ]) {
    const tokens = query.split(/\s+/).map(fold).filter(Boolean);
    const phrase = tokens.join('');
    const expected = search.map(([label, words]) =>
      !tokens.every((t) => words.includes(t)) ? 3 : label === phrase ? 0 : label.startsWith(phrase) ? 1 : 2,
    );
    assert.deepEqual(call('ShapeLibrary.ranks', tokens), expected, query);
  }
  assert.throws(() => call('ShapeLibrary.cards', [12751]), /未知组件索引/);
});
