import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import ts from 'typescript';
import { hostTemplates } from '../src/host-templates.ts';
import {
  isLanguage,
  keyLabel,
  languages,
  locale,
  message,
  localizedPaperPrompt,
  setLanguage,
  th,
  tr,
} from '../src/i18n.ts';

const src = new URL('../src/', import.meta.url);
test('Windows key hints preserve macOS labels and localized words', () => {
  const keys = "⌘S ⇧⌘Z ⌥⌘' ⌘,";
  assert.equal(keyLabel(keys, false), keys);
  assert.equal(keyLabel(keys, true), "Ctrl+S Ctrl+Shift+Z Ctrl+Alt+' Ctrl+,");
  assert.equal(keyLabel('Optional Option Opción Wahltaste', true), 'Optional Alt Alt Alt-Taste');
});
const read = (file) => readFileSync(new URL(file, src), 'utf8');
const json = (file) => JSON.parse(read(file));
const native = json('../src-tauri/src/native-keys.json');
const translated = Object.keys(languages).filter((lang) => lang !== 'zh-CN');
const slots = (s) => (s.match(/\{\d+\}/g) || []).sort();
const prompt = read('editor/paper-prompt.txt');
const specimen = (s) => s.match(/^# SCIDRAW_EXAMPLE_BEGIN$[\s\S]*?^# SCIDRAW_EXAMPLE_END$/m)?.[0];

test('catalogs cover UI labels, commands, the common library and every prompt instruction', () => {
  const keys = new Set(native);
  assert.equal(keys.size, native.length);
  for (const { key } of hostTemplates) keys.add(key);
  function visit(node) {
    if (
      ts.isCallExpression(node) &&
      ts.isIdentifier(node.expression) &&
      ['tr', 'th'].includes(node.expression.text) &&
      node.arguments[0] &&
      ts.isStringLiteralLike(node.arguments[0])
    )
      keys.add(node.arguments[0].text);
    ts.forEachChild(node, visit);
  }
  for (const rel of readdirSync(src, { recursive: true }).filter((path) => /\.tsx?$/.test(path))) {
    visit(ts.createSourceFile(rel, read(rel), ts.ScriptTarget.Latest, true));
  }
  for (const row of json('../../../packages/shapes/common.json')) {
    for (const field of row.slice(1, 4)) {
      for (const part of field.split(' · ')) if (/\p{Script=Han}/u.test(part)) keys.add(part);
    }
  }
  for (const line of prompt.replace(specimen(prompt), '').split('\n')) if (line) keys.add(line);
  const base = json('locales/en.json');
  for (const key of keys) assert.ok(base[key], 'en missing ' + key);
  const frozen = Object.keys(json('locales/fr.json')).sort();
  for (const lang of translated) {
    const catalog = json('locales/' + lang + '.json');
    if (lang !== 'en') assert.deepEqual(Object.keys(catalog).sort(), frozen);
    for (const key of Object.keys(catalog)) assert.ok(Object.hasOwn(base, key), 'Unknown key ' + key);
    for (const [key, value] of Object.entries(catalog)) {
      assert.ok(value.trim(), lang + ' empty ' + key);
      assert.deepEqual(slots(value), slots(key), lang + ' ' + key);
      if (!['ja', 'zh-Hant'].includes(lang)) assert.doesNotMatch(value, /\p{Script=Han}/u, key);
    }
  }
});

test('language changes preserve the plugin specimen, formula syntax and arbitrary data in slots', async () => {
  for (const code of Object.keys(languages)) {
    await setLanguage(code);
    assert.equal(locale(), code);
    assert.equal(tr('复制绘图指引'), code === 'zh-CN' ? '复制绘图指引' : 'Copy drawing guide');
    const output = localizedPaperPrompt(prompt);
    assert.equal(specimen(output), specimen(prompt));
    assert.ok(Buffer.byteLength(output) < 65000);
    if (code === 'zh-CN') assert.equal(output, prompt);
    else assert.notEqual(output, prompt);
    assert.ok(tr('支持上下标、常用希腊字母及 \\frac{a}{b}').includes('\\frac{a}{b}'));
    const text = '{0} $& 智能对齐 </span>';
    assert.ok(tr('已保存 {0}', text).includes(text));
    assert.equal(tr('__proto__'), '__proto__');
    assert.equal(th('<x>{0} & "a"', 'safe'), '&lt;x&gt;safe &amp; &quot;a&quot;');
  }
  await setLanguage('en');
  assert.equal(message('已保存 保存工程.scidraw'), 'Saved 保存工程.scidraw');
  assert.equal(
    message('已保存 {0}.scidraw。历史版本未完整记录，EIO'),
    'Saved {0}.scidraw. Version history is incomplete. EIO',
  );
  assert.equal(message('第 2 条连线引用了不存在的节点。'), 'Connector 2 references a missing node.');
  assert.equal(
    message('第 2 行、第 4 列不是有效数值，请修改或取消该列'),
    'Invalid number in row 2, column 4. Correct it or deselect the column.',
  );
  assert.equal(
    message('局部放大图的实际分辨率低于设定值'),
    'Effective resolution of Magnified inset is below the target',
  );
  assert.equal(
    message('选区模板校验失败。第 2 条连线引用了不存在的节点。'),
    'Selection template validation failed. Connector 2 references a missing node.',
  );
  assert.equal(message('未知错误 test'), '未知错误 test');
  assert.equal(isLanguage('constructor'), false);
  await assert.rejects(setLanguage('../whatever'));
  const old = setLanguage('es');
  await setLanguage('zh-CN');
  assert.equal(await old, false);
  assert.equal(locale(), 'zh-CN');
});

test('GitHub introductions and their language links match the desktop language menu', () => {
  const repository = new URL('../../../', src);
  const docs = new URL('docs/i18n/', repository);
  const pages = Object.entries(languages).map(([code, name]) => {
    const location = { en: 'README.md', 'zh-CN': 'README.zh-CN.md' }[code] ?? 'docs/i18n/' + code + '.md';
    return { name, url: new URL(location, repository) };
  });
  const guides = pages.filter(({ url }) => url.href.startsWith(docs.href));
  assert.deepEqual(
    readdirSync(docs).filter((file) => file.endsWith('.md')).sort(),
    guides.map(({ url }) => url.href.slice(docs.href.length)).sort(),
  );
  for (const { name, url } of pages) {
    const text = readFileSync(url, 'utf8');
    const nav = text.match(/<p[^>]*>[^]*?<\/p>/g)?.find((p) => p.includes('<strong>' + name + '</strong>'));
    assert.ok(nav, 'Missing the current language in ' + url.pathname);
    const links = [...nav.matchAll(/<a href="([^"]+)">([^<]+)<\/a>/g)];
    const expected = pages.filter((page) => page.name !== name);
    assert.equal(links.length, expected.length, url.pathname);
    for (const page of expected) {
      assert.ok(
        links.some(([, href, label]) => label === page.name && new URL(href, url).href === page.url.href),
        name + ' → ' + page.name,
      );
    }
  }
});
