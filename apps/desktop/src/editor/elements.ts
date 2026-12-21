// Required only after React has mounted the workbench.
export const $ = <T extends Element = HTMLElement>(s: string) => document.querySelector<T>(s)!;
export const desk = $('#desk'),
  board = $('#board'),
  canvas = $<SVGSVGElement>('#canvas'),
  menu = $('#menu'),
  dlg = $<HTMLDialogElement>('#dialog');
export const esc = (v: unknown) =>
  String(v ?? '').replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]!,
  );
export const iconPaths: Record<string, string> = {
  settings: 'M9.6 3.9 10.2 2h3.6l.6 1.9 2 .85 1.8-.9 2.55 2.55-.9 1.8.85 2 1.9.6v3.6l-1.9.6-.85 2 .9 1.8-2.55 2.55-1.8-.9-2 .85-.6 1.9h-3.6l-.6-1.9-2-.85-1.8.9-2.55-2.55.9-1.8-.85-2-1.9-.6v-3.6l1.9-.6.85-2-.9-1.8L5.8 3.85l1.8.9Z M8.5 12.6a3.5 3.5 0 1 1 7 0 3.5 3.5 0 1 1-7 0Z',
  smartGuide: 'M12 2V22M3 5H21V10H3ZM7 14H17V19H7Z',
  globe: 'M22 12A10 10 0 1 1 2 12A10 10 0 1 1 22 12M2 12H22M12 2C6 8 6 16 12 22C18 16 18 8 12 2',
  photo: 'M3 4H21V20H3Z M3 17L9 11L14 16L17 13L21 17 M16 7A1.5 1.5 0 1 0 16.1 7Z',
  chart: 'M3 3V21H21 M6 15L11 9L15 13L21 5 M6 18V17 M11 18V13 M16 18V16 M21 18V9',
  brush: 'M4 4H17V10H4ZM17 7H21V13H11V16M9 16H13V22H9Z',
  boolean: 'M13 8A6 6 0 1 0 8 14 M21 15A6 6 0 1 0 9 15A6 6 0 1 0 21 15Z',
  workshop: 'M8 3H16M10 3V10L4 19Q3 21 6 21H18Q21 21 20 19L14 10V3M8 14H16',
  palette: 'M12 3C6 3 2 7 2 12S6 21 11 21Q14 21 13 18T16 15C24 15 22 3 12 3ZM7 11h1M11 7h1M16 9h1M7 15h1',
  save: 'M4 4H16L20 8V20H4Z M8 4V10H16V4 M8 20V14H16V20',
  undo: 'M9 5L4 10L9 15 M4 10H14A6 6 0 0 1 14 22',
  redo: 'M15 5L20 10L15 15 M20 10H10A6 6 0 0 0 10 22',
  down: 'M6 9L12 15L18 9',
  up: 'M6 15L12 9L18 15',
  pages: 'M7 3h14v14H7z M3 7v14h14',
  arrange: 'M4 3v18 M8 5h13v5H8z M8 14h8v5H8z',
  star: 'M12 3L14.9 8.9L21.4 9.8L16.7 14.4L17.8 20.9L12 17.8L6.2 20.9L7.3 14.4L2.6 9.8L9.1 8.9Z',
  recent: 'M3 11A9 9 0 1 1 5.5 18.2 M3 5V11H9 M12 7V12L15.4 14',
  next: 'M9 5L16 12L9 19',
  prev: 'M15 5L8 12L15 19',
  pointer: 'M5 3L20 13L13 14L10 21Z',
  hand: 'M6 13V6A1.6 1.6 0 0 1 9.2 6V11V3.7A1.6 1.6 0 0 1 12.4 3.7V11V4.7A1.6 1.6 0 0 1 15.6 4.7V12V7.7A1.6 1.6 0 0 1 18.8 7.7V15Q18.8 21 13 21H11Q8 21 6 18L2.4 13Q1.5 10 4.5 11Z',
  shape: 'M4 4H20V20H4Z',
  ellipse: 'M3 12A9 7 0 1 1 21 12A9 7 0 1 1 3 12Z',
  connect: 'M4 6H12V18H21M17 14L21 18L17 22 M4 4A2 2 0 1 0 4.001 4Z',
  text: 'M5 7V4H19V7M12 4V20M8 20H16',
  math: 'M18 6C18 2 13 2 12 6L9 18C8 22 3 22 3 18M7 10H15M15 14L21 20M21 14L15 20',
  check: 'M12 2L20 5V12Q20 18 12 22Q4 18 4 12V5Z M8.5 11.5L11 14L16 9',
  export: 'M12 15V3M7 8L12 3L17 8M4 13V20H20V13',
  left: 'M3 4H21V20H3ZM10 4V20',
  right: 'M3 4H21V20H3ZM14 4V20',
  find: 'M18 10A7.5 7.5 0 1 1 3 10A7.5 7.5 0 1 1 18 10M16 16L21 21',
  plugin: 'M4 9V4H9A3 3 0 1 1 15 4H20V9A3 3 0 1 0 20 15V20H15A3 3 0 1 0 9 20H4V15A3 3 0 1 0 4 9Z',
  plus: 'M5 12H19M12 5V19',
  minus: 'M5 12H19',
  close: 'M6 6L18 18M18 6L6 18',
  more: 'M5 12H5.1M12 12H12.1M19 12H19.1',
  fit: 'M4 9V4H9M15 4H20V9M20 15V20H15M9 20H4V15',
  lattice: 'M3 3H21V21H3ZM9 3V21M15 3V21M3 9H21M3 15H21',
  grid: 'M4 4H10V10H4ZM14 4H20V10H14ZM4 14H10V20H4ZM14 14H20V20H14Z',
  keyboard:'M2 5h20v14H2zM5 9h1m3 0h1m3 0h1m3 0h1M5 12h1m3 0h1m3 0h1m3 0h1M8 15h8',
  sampler: 'M17 4a2.1 2.1 0 0 1 3 3l-4 4 1.5 1.5-2 2L10 9l2-2 1.5 1.5L17 4ZM11 10l-7 7-1 4 4-1 7-7',
  effects: 'M12 2C9 7 5 11 5 15a7 7 0 0 0 14 0c0-4-4-8-7-13ZM6 16h12M8 13h8M10 10h4',
  transform: 'M2 17a10 10 0 0 1 14-13l3 3M19 2v5h-5M7 14l8-5 5 8-8 5z',
  front: 'M8 4h12v12H8z M4 8v12h12',
  back: 'M4 8h12v12H4z M8 4h12v12',
  flip: 'M12 3v18M8 5L2 18h6zM16 5v13h6z',
  repeat: 'M4 9V7h15l-4-4M20 15v2H5l4 4',
  group: 'M3 3h5v5H3zM16 3h5v5h-5zM3 16h5v5H3zM16 16h5v5h-5zM8 5h8m3 3v8M8 19h8M5 8v8',
  vertices: 'M3 16h4v4H3zM10 4h4v4h-4zM17 16h4v4h-4z M6 16l5-8m2 0 5 8M7 18h10',
  curve: 'M3 16h4v4H3zM17 4h4v4h-4zM5 16V6H17M4 6h2',
  line: 'M3 16h4v4H3zM17 4h4v4h-4zM7 16L17 8',
  done: 'M4 12l5 5L20 6',
  matrix: 'M2 8L12 3L22 8L12 13ZM2 12L12 17L22 12M2 16L12 21L22 16',
  strip: 'M3 6H21V18H3ZM7.5 6V18M12 6V18M16.5 6V18',
  block: 'M5 6H19V18H5ZM2 12H5M19 12H22',
  operator: 'M3 12A9 9 0 1 1 21 12A9 9 0 1 1 3 12ZM8 12H16M12 8V16',
  lock: 'M5 10H19V21H5ZM8 10V7A4 4 0 0 1 16 7V10M12 14V17',
  unlock: 'M5 10H19V21H5ZM8 10V7A4 4 0 0 1 16 7M12 14V17',
  edit: 'M4 20L9 19L21 7L17 3L5 15ZM14 6L18 10',
  duplicate: 'M8 8H20V20H8ZM4 16V4H16',
  trash: 'M3 6H21M6 6L7 21H17L18 6M9 6V3H15V6M10 10V17M14 10V17',
  new: 'M5 3H15L20 8V21H5ZM14 3V9H20M9 15H16M12.5 12V18',
  open: 'M3 18V5H10L12 8H20V11M3 19L6 11H22L19 19Z',
  help: 'M2 12A10 10 0 1 1 22 12A10 10 0 1 1 2 12M9 9A3 3 0 1 1 13 12Q12 12 12 14M12 17H12.1',
  agent: 'M9 14L15 8M13 5L16 2A4 4 0 0 1 22 8L18 12M11 18L8 21A4 4 0 0 1 2 15L6 11',
};
export const icon = (k: string, size = 17) =>
  `<svg viewBox="0 0 24 24" width="${size}" height="${size}" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="${k === 'more' ? 3.5 : 1.7}" aria-hidden="true"><path d="${iconPaths[k] || iconPaths.grid}"/></svg>`;

export const button = (cmd: string, label: string, k = '', cls = 'secondary', title = '', extra = '') =>
  `<button type="button" class="${cls}" data-action="${cmd}" title="${esc(title || label)}" aria-label="${esc(title || label)}" ${extra}>${k ? icon(k) : ''}${label}</button>`;
export const ib = (cmd: string, title: string, k = cmd, on = false, off = false) =>
  button(cmd, '', k, 'icon' + (on ? ' on' : ''), title, off ? 'disabled' : '');
export const fmt = (n: number) => Number(n.toFixed(2)).toString();
export const $$ = <T extends Element = HTMLElement>(s: string) => Array.from(document.querySelectorAll<T>(s));
