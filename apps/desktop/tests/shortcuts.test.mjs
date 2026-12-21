import { test } from 'node:test';
import assert from 'node:assert/strict';
import { actionFor, chordOf, defaults, displayKey, names, reserved, titleWithKey } from '../src/shortcuts.ts';
import { languages, setLanguage } from '../src/i18n.ts';

test('the entire shortcut table is labeled and disjoint from menus', async () => {
  const used = new Set();
  for (const code of Object.keys(languages)) {
    await setLanguage(code);
    assert.deepEqual(Object.keys(names()).sort(), Object.keys(defaults).sort());
    assert.ok(Object.values(names()).every(Boolean));
  }
  for (const key of Object.values(defaults)) {
    if (!key) continue;
    assert.ok(!used.has(key) && !reserved.has(key), key);
    used.add(key);
  }
});
test('drawing keys follow remaps and ignore composition and dead keys', () => {
  const map = { sampler: 'Shift+U', duplicate: '', ellipse: 'Cmd+Alt+P' };
  assert.equal(actionFor({ key: 'U', shiftKey: true }, map), 'sampler');
  assert.equal(actionFor({ key: 'i', code: 'KeyI' }, map), undefined);
  assert.equal(actionFor({ key: 'd', metaKey: true }, map), undefined);
  assert.equal(actionFor({ key: 'π', code: 'KeyP', metaKey: true, altKey: true }, map), 'ellipse');
  assert.equal(actionFor({ key: 'r', isComposing: true }, map), undefined);
  assert.equal(actionFor({ key: 'r', keyCode: 229 }, map), undefined);
  assert.equal(chordOf({ key: 'Dead', code: 'KeyE', altKey: true }), '');
  assert.equal(chordOf({ key: 'q', code: 'KeyA' }), 'Q');
  assert.equal(chordOf({ key: 'F19', code: 'F19' }), 'F19');
  assert.equal(chordOf({ key: 'F20', code: 'F20' }), '');
  assert.equal(displayKey('Cmd+Ctrl+Alt+Shift+B'), '⌃⌥⇧⌘B');
  assert.equal(titleWithKey(map, 'duplicate', 'Copy'), 'Copy');
  assert.equal(titleWithKey(map, 'sampler', 'Pick'), 'Pick  ⇧U');
});
test('Windows uses Ctrl for the primary modifier and leaves AltGr text alone', () => {
  const key = { key: 'c', code: 'KeyC', ctrlKey: true, altKey: true };
  assert.equal(chordOf(key, true), defaults.copyStyle);
  assert.equal(displayKey(defaults.copyStyle, true), 'Ctrl+Alt+C');
  assert.equal(chordOf({ key: 'g', ctrlKey: true, shiftKey: true }, true), defaults.ungroup);
  assert.equal(displayKey(defaults.ungroup, true), 'Ctrl+Shift+G');
  assert.equal(chordOf({ ...key, getModifierState: (name) => name === 'AltGraph' }, true), '');
  assert.equal(chordOf({ ...key, key: '€', code: 'KeyE' }, true), '');
  assert.equal(chordOf({ ...key, metaKey: true }, true), '');
  assert.equal(chordOf({ ...key, isComposing: true }, true), '');
});
