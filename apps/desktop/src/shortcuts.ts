import { isWindows, tr } from './i18n.ts';
import table from './shortcuts.json' with { type: 'json' };

export type KeyMap = Record<string, string>;
export const defaults: KeyMap = table.defaults;
export const reserved = new Set([...table.reserved, ...(isWindows ? table.windowsReserved : [])]);
export const names = (): KeyMap => ({
  pointer: tr('选择'),
  hand: tr('平移画布'),
  shape: tr('矩形'),
  ellipse: tr('椭圆'),
  text: tr('文字'),
  math: tr('公式'),
  connect: tr('连线'),
  brush: tr('格式刷'),
  sampler: tr('吸管取色'),
  vertices: tr('编辑顶点'),
  appearance: tr('设置外观'),
  effects: tr('效果'),
  transform: tr('变换'),
  repeat: tr('重复上一次操作'),
  duplicate: tr('复制对象'),
  copyStyle: tr('复制格式'),
  pasteStyle: tr('粘贴格式'),
  lockPosition: tr('固定位置和尺寸'),
  group: tr('编组'),
  ungroup: tr('取消编组'),
  arrange: tr('编组与排版'),
  front: tr('置于顶层'),
  back: tr('置于底层'),
  raise: tr('上移一层'),
  lower: tr('下移一层'),
  selectAll: tr('全选'),
  preflight: tr('投稿前检查'),
  aiDraw: tr('AI 论文绘图'),
  recognize: tr('AI 论文识图'),
  workshop: tr('科研工具'),
});
export const shortcut = (map: KeyMap, action: string) => map?.[action] ?? defaults[action] ?? '';
export function displayKey(chord: string, windows = isWindows) {
  if (windows) return chord.replace(/^Cmd\+/, 'Ctrl+');
  const key = chord.split('+').at(-1) ?? '';
  return (
    (chord.includes('Ctrl+') ? '⌃' : '') +
    (chord.includes('Alt+') ? '⌥' : '') +
    (chord.includes('Shift+') ? '⇧' : '') +
    (chord.includes('Cmd+') ? '⌘' : '') +
    key
  );
}
export function titleWithKey(map: KeyMap, action: string, name: string) {
  const hint = displayKey(shortcut(map, action));
  return hint ? name + '  ' + hint : name;
}

export function chordOf(e: KeyboardEvent, windows = isWindows) {
  if (e.isComposing || e.keyCode === 229 || e.key === 'Dead' || e.key === 'Process') return '';
  // The shared table uses Cmd for the primary modifier. Windows Ctrl maps
  // to it, while OS shortcuts and AltGr text must stay with the system.
  if (windows && (e.metaKey || e.getModifierState?.('AltGraph') ||
      (e.ctrlKey && e.altKey && e.key.length === 1 && !/^[a-z0-9]$/i.test(e.key)))) return '';
  // Option can replace the printed letter with a symbol. The physical key
  // still identifies the configured command on those keyboards.
  const raw =
    e.key.length === 1 && /^[a-z0-9]$/i.test(e.key)
      ? e.key.toUpperCase()
      : e.code?.replace(/^(?:Key|Digit)/, '') || e.key;
  if (!/^(?:[A-Z0-9]|F(?:[1-9]|1[0-9]))$/.test(raw)) return '';
  return (
    ((windows ? e.ctrlKey : e.metaKey) ? 'Cmd+' : '') +
    (!windows && e.ctrlKey ? 'Ctrl+' : '') +
    (e.altKey ? 'Alt+' : '') +
    (e.shiftKey ? 'Shift+' : '') +
    raw
  );
}
export function actionFor(e: KeyboardEvent, map: KeyMap) {
  const chord = chordOf(e);
  if (!chord || reserved.has(chord)) return;
  return Object.keys(defaults).find((k) => shortcut(map, k) === chord);
}
