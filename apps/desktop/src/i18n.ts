import { hostTemplates } from './host-templates.ts';

// Use source labels for Simplified Chinese. Frozen locales keep their existing
// translations and use English for new UI. Never look up user artwork here.
export const languages = {
  'zh-CN': '简体中文',
  'zh-Hant': '繁體中文',
  en: 'English',
  fr: 'Français',
  ja: '日本語',
  de: 'Deutsch',
  es: 'Español',
} as const;
export type Language = keyof typeof languages;
type Messages = Record<string, string>;
export const isLanguage = (code: string): code is Language => Object.hasOwn(languages, code);
// Keep imports literal so Vite includes each language as its own lazy chunk.
const catalogs: Record<Exclude<Language, 'zh-CN'>, () => Promise<{ default: Messages }>> = {
  'zh-Hant': () => import('./locales/zh-Hant.json', { with: { type: 'json' } }),
  en: () => import('./locales/en.json', { with: { type: 'json' } }),
  fr: () => import('./locales/fr.json', { with: { type: 'json' } }),
  ja: () => import('./locales/ja.json', { with: { type: 'json' } }),
  de: () => import('./locales/de.json', { with: { type: 'json' } }),
  es: () => import('./locales/es.json', { with: { type: 'json' } }),
};
let active: Language = 'zh-CN';
let messages: Messages = {};
let request = 0;

export const locale = () => active;
export async function setLanguage(code: Language) {
  if (!isLanguage(code)) throw new Error(tr('不支持此语言'));
  const ticket = ++request;
  let next: Messages = {};
  if (code === 'en') next = (await catalogs.en()).default;
  else if (code !== 'zh-CN') {
    const [english, selected] = await Promise.all([catalogs.en(), catalogs[code]()]);
    next = { ...english.default, ...selected.default };
  }
  if (ticket !== request) return false;
  messages = next;
  active = code;
  if (typeof document !== 'undefined') {
    document.documentElement.lang = code;
    if (isWindows) document.documentElement.dataset.platform = 'windows';
    document.title = tr('SciDraw 科研绘图');
  }
  return true;
}

export const isWindows = typeof window !== 'undefined' && window.navigator.platform.startsWith('Win');

// Only transform UI strings before interpolation. Never rewrite artwork,
// file names, formulae or user data passed into a translation slot.
export function keyLabel(text: string, windows = isWindows) {
  if (!windows) return text;
  return text
    .replaceAll('⇧⌘', 'Ctrl+Shift+')
    .replaceAll('⌥⌘', 'Ctrl+Alt+')
    .replaceAll('⌘', 'Ctrl+')
    .replaceAll('Wahltaste', 'Alt-Taste')
    .replace(/\b(?:Option|Opción)\b/g, 'Alt');
}
const lookup = (source: string) => {
  const label = Object.hasOwn(messages, source) ? messages[source]! : source;
  return isWindows && /⌘|Option|Contents\/Resources\//.test(source)
    ? keyLabel(label).replaceAll('Contents/Resources/ShapeNotices.txt', 'ShapeNotices.txt')
    : label;
};
const format = (pattern: string, args: unknown[]) =>
  args.length ? pattern.replace(/\{(\d+)\}/g, (_, n) => String(args[Number(n)] ?? '')) : pattern;

export function tr(source: string, ...args: unknown[]) {
  return format(lookup(source), args);
}

// HTML slots retain the same escaping contract as the editor templates.
// Text in the catalog is always escaped. Slots can be SVG icons or escaped data.
export function th(source: string, ...html: unknown[]) {
  const pattern = lookup(source).replace(
    /[&<>"']/g,
    (ch) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[ch]!,
  );
  return format(pattern, html);
}

// Keep the trusted Python specimen byte-identical to the bundled example.
// Only standalone instruction lines in SciDraw's own prompt are localized.
export function localizedPaperPrompt(template: string) {
  return template
    .split(/(^# SCIDRAW_EXAMPLE_BEGIN$[\s\S]*?^# SCIDRAW_EXAMPLE_END$)/m)
    .map((part, i) =>
      i === 1
        ? part
        : part
            .split('\n')
            .map((line) => tr(line))
            .join('\n'),
    )
    .join('');
}

const nestedDiagnostics = new Set([
  '图形校验失败。{0}',
  '未提交本次编辑，已保留原图。{0}',
  '选区模板校验失败。{0}',
  '已保存 {0}。历史版本未完整记录，{1}',
  '{0} 第 {1} 行，{2}',
  '恢复文件无法读取或另存。请保留原文件。{0}',
]);

// Only use this for messages emitted by the host. Names, imported text and
// object parameters are data and never pass through this function.
export function message(source: string): string {
  return hostMessage(source, 0);
}

function hostMessage(source: string, depth: number): string {
  if (!source || active === 'zh-CN' || !/\p{Script=Han}/u.test(source)) return source;
  if (source.startsWith('Error: ')) source = source.slice(7);
  if (Object.hasOwn(messages, source)) return lookup(source);
  // Match literal separators, never a user-supplied regular expression. A slot
  // may contain a file name, tag, or object name identical to a UI string.
  for (const { key, parts } of hostTemplates) {
    if (!source.startsWith(parts[0]!) || !source.endsWith(parts.at(-1)!)) continue;
    const args: string[] = [];
    let pos = parts[0]!.length;
    for (let i = 1; i < parts.length; i++) {
      const part = parts[i]!;
      const end = i === parts.length - 1 ? source.length - part.length : source.indexOf(part, pos);
      if (end <= pos) break;
      args.push(source.slice(pos, end));
      pos = end + part.length;
    }
    if (args.length !== parts.length - 1 || pos !== source.length) continue;
    if (key === '{0}请输入 {1} 至 {2} 的整数' || key === '{0}的实际分辨率低于设定值' || key === '{0}图形') {
      args[0] = tr(args[0]!);
    }
    // A few messages wrap another diagnostic. Only their final slot is
    // diagnostic text. In particular, never format a file name as a message.
    if (depth < 3 && nestedDiagnostics.has(key)) {
      const last = args.length - 1;
      args[last] = hostMessage(args[last]!, depth + 1);
    }
    return tr(key, ...args);
  }
  return source;
}
