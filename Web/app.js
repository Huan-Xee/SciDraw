'use strict';
const $ = (s) => document.querySelector(s),
  $$ = (s) => Array.from(document.querySelectorAll(s));
const desk = $('#desk'),
  board = $('#board'),
  canvas = $('#canvas'),
  menu = $('#menu'),
  dlg = $('#dialog');
const esc = (v) =>
  String(v ?? '').replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c],
  );
const iconPaths = {
  save: 'M4 4H16L20 8V20H4Z M8 4V10H16V4 M8 20V14H16V20',
  undo: 'M9 5L4 10L9 15 M4 10H14A6 6 0 0 1 14 22',
  redo: 'M15 5L20 10L15 15 M20 10H10A6 6 0 0 0 10 22',
  down: 'M6 9L12 15L18 9',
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
const icon = (k, size = 17) =>
  `<svg viewBox="0 0 24 24" width="${size}" height="${size}" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="${k === 'more' ? 3.5 : 1.7}" aria-hidden="true"><path d="${iconPaths[k] || iconPaths.grid}"/></svg>`;
const logo = `<svg viewBox="0 0 32 32"><path fill="#244DB4" d="M1 20L16 12L31 20L16 29Z"/><path fill="#659BFF" stroke="white" d="M1 15L16 7L31 15L16 24Z"/><path fill="#2864E5" stroke="white" d="M1 10L16 2L31 10L16 19Z"/><path fill="none" stroke="white" stroke-width="1.5" d="M10 10L16 7L22 10L16 14Z"/></svg>`;
const button = (cmd, label, k = '', cls = 'secondary', title = '', extra = '') =>
  `<button type="button" class="${cls}" data-action="${cmd}" title="${esc(title || label)}" aria-label="${esc(title || label)}" ${extra}>${k ? icon(k) : ''}${label}</button>`;
const ib = (cmd, title, k = cmd, on = false, off = false) =>
  button(cmd, '', k, 'icon' + (on ? ' on' : ''), title, off ? 'disabled' : '');
const fmt = (n) => Number(n.toFixed(2)).toString(),
  current = () => state.doc,
  paper = () => current().boards[0];
const objs = () => [...current().nodes, ...current().edges],
  find = (k) => objs().find((x) => x.id === k),
  chosen = () => state.selected.map(find).filter(Boolean);
const kind = (n) => (n.from ? 'connect' : n.type.split('.')[1]),
  symbol = (n) => (n.snapshot ? (n.params.count ? 'strip' : 'plugin') : kind(n));
const lib = (t) => ShapeLibrary.get(t) || state.catalog.find((c) => c.type === t);
// React installs its host before loading this script. In the Swift app this
// script also owns the toolbar, the WebKit message handler and the handshake.
const desktopUI = window.scidrawUI;
const post = desktopUI
  ? window.post
  : (action, fields = {}) => window.webkit.messageHandlers.host.postMessage({ action, ...fields });
const edit = (ops, label) => post('edit', { revision: current().revision, ops, label });
const select = (ids) => post('select', { ids });
let state,
  slot = 'library',
  panel = 'props',
  search = '',
  tool = 'pointer',
  drag = null,
  from = null,
  space = false,
  unit = 4,
  pan = [0, 0],
  autofit = true;
let dialogType = '',
  validation = null,
  toastTimer,
  hoverTile = null,
  heldLeft = false,
  heldRight = false;
function tip(t, error = false) {
  if (dlg.open) {
    $('#problem').className = error ? '' : 'positive';
    $('#problem').textContent = t;
    return;
  }
  const el = $('#toast');
  el.textContent = t;
  el.className = error ? 'error' : '';
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (el.hidden = true), error ? 4500 : 2500);
}
function frame({ statusOnly = false } = {}) {
  if (desktopUI) {
    desktopUI.project(state, { tool, slot, panel }, unit, iconPaths);
  } else {
    if (!statusOnly) renderWebToolbar();
    renderWebFooter();
  }
  if (!statusOnly) GridView.controls(state.gridPrefs);
}
function renderWebToolbar() {
  const d = current(),
    active = tool === 'connect';
  const snap = button(
    'snap',
    '智能对齐<i aria-hidden="true"></i>',
    '',
    'snap-toggle',
    '智能对齐  ⌘;  ·  按住 Option 暂停吸附',
    'role="switch" aria-checked="' + String(state.snapEnabled) + '"',
  );
  const gridToggle = button(
    'gridSnap',
    '网格对齐<i aria-hidden="true"></i>',
    '',
    'snap-toggle',
    "网格对齐  ⌥⌘'  ·  按住 Option 暂停吸附",
    'role="switch"',
  );
  const gridSettings = button(
    'gridSettings',
    icon('down', 12),
    'lattice',
    'icon',
    '标尺与网格设置',
    'aria-controls="grid-popover"',
  );
  $('#bar').innerHTML =
    `<div class="hgroup"><button class="brand" title="文件菜单" data-action="file">${logo}SciDraw</button><i class="divider"></i>
 <button class="filename" data-action="file"><span class="ellipsis">${esc(d.title)}</span>${icon('down', 13)}</button>
 ${ib('save', '保存工程  ⌘S')}<i class="divider"></i>${ib('undo', '撤销  ⌘Z', 'undo', false, !state.undo)}${ib('redo', '重做  ⇧⌘Z', 'redo', false, !state.redo)}</div>
 <div class="tools">${ib('pointer', '选择  V', 'pointer', tool === 'pointer')}${ib('hand', '平移画布  H', 'hand', tool === 'hand')}<i class="divider"></i>${ib('shape', '插入矩形  R')}${ib('text', '插入文字  T')}${ib('math', '插入公式  F')}${ib('connect', '连接两个端口  L', 'connect', active)}<i class="divider"></i>${snap}${gridToggle}${gridSettings}</div>
 <div class="header">${ib('agent', '外部 Agent', 'agent', state.enabled)}${ib('plugins', '插件管理', 'plugin')}<i class="divider"></i>${button('check', '检查', 'check', 'padded')}${button('export', '导出', 'export', 'primary', '导出图稿  ⇧⌘E')}</div>`;
  $('#left nav').innerHTML =
    button('library', '组件库', '', slot === 'library' ? 'tab' : '') +
    button('layers', '图层', '', slot === 'layers' ? 'tab' : '') +
    ib('left', '收起组件栏');
  $('#right nav').innerHTML =
    button('props', '属性', '', panel === 'props' ? 'tab' : '') +
    button(
      'history',
      '变更' + (state.proposals.length ? ' · ' + state.proposals.length : ''),
      '',
      panel === 'history' ? 'tab' : '',
    ) +
    ib('right', '收起属性栏');
}
function renderWebFooter() {
  const valid = state.access.filter((a) => a.valid).length,
    wait = state.pending.length + state.proposals.length;
  const info = wait
    ? `待确认 ${wait} 项`
    : valid
      ? `已授权 ${valid} · 仅限选区`
      : state.enabled
        ? '等待配对'
        : '未连接';
  $('footer').innerHTML =
    `${ib('left', '显示或隐藏组件栏')}<span>画板 1 / 1</span><i class="divider"></i><span>选中 ${state.selected.length} 项</span><span class="wide"> · 修订 ${current().revision}</span>
 <i class="divider"></i><button data-action="save" title="${esc(state.filename)}">${state.dirty ? '● 未保存' : state.filename ? '已保存' : '未存盘'}</button><div class="grow"></div>
 <button data-action="agent"><i class="statusDot ${wait ? 'pending' : valid ? 'active' : ''}"></i>Agent ${info}</button>
 ${state.enabled ? button('off', '断开', '', 'danger') : ''}<i class="divider"></i>${ib('minus', '缩小')}<button data-action="actual" id="scale">${Math.round(((unit * 25.4) / 96) * 100)}%</button>${ib('plus', '放大')}${button('fit', '适合窗口', 'fit', '', '适合窗口  ⌘0')}${ib('right', '显示或隐藏属性栏')}${ib('help', '入门与快捷键')}`;
}
function primitive(p) {
  const style = `fill="${esc(p.fill || 'none')}" stroke="${esc(p.stroke || 'none')}" stroke-width="${p.sw ?? 0.25}"`;
  if (p.kind === 'path') return `<path d="${esc(p.d)}" ${style}/>`;
  if (p.kind === 'text')
    return `<text x="${p.x}" y="${p.y}" font-size="${p.size}" font-weight="${p.weight || 400}" font-style="${p.italic ? 'italic' : 'normal'}" text-anchor="${p.anchor || 'start'}" ${style}>${esc(p.text)}</text>`;
  if (p.kind === 'ellipse')
    return `<ellipse cx="${p.x + p.w / 2}" cy="${p.y + p.h / 2}" rx="${p.w / 2}" ry="${p.h / 2}" ${style}/>`;
  return `<rect x="${p.x}" y="${p.y}" width="${p.w}" height="${p.h}" rx="${p.r || 0}" ${style}/>`;
}
function thumb(c) {
  if (ShapeLibrary.get(c.type)) return ShapeLibrary.thumb(c.type);
  const k = c.type.split('.')[1],
    a = '#4770AF',
    b = '#D7E4FA';
  let g = '';
  if (c.definition?.parts)
    return `<svg viewBox="-4 -2 ${c.sizeMm[0] + 8} ${c.sizeMm[1] + 4}">${c.definition.parts.map(primitive).join('')}</svg>`;
  if (k === 'matrix')
    g = [0, 1, 2]
      .map(
        (i) =>
          `<g transform="translate(${7 + i * 4},${10 - i * 4})"><rect width="25" height="21" rx="1" fill="${i === 2 ? '#eaf2ff' : b}" stroke="${a}"/>${i === 2 ? `<path d="M8 0V21M17 0V21M0 7H25M0 14H25" stroke="${a}" stroke-width=".8"/>` : ''}</g>`,
      )
      .join('');
  else if (k === 'strip' || (c.kind === 'component' && c.definition))
    g =
      Array.from(
        { length: 10 },
        (_, i) =>
          `<rect x="${1 + i * 5}" y="10" width="4" height="14" rx=".5" fill="${i < 6 ? '#acbede' : a}"/>`,
      ).join('') + `<path d="M31 8V5H50V8M1 26V29H50V26" stroke="${a}" fill="none"/>`;
  else if (c.kind === 'template')
    g = `<path d="M7 8H25V17H44M7 26H25V17" fill="none" stroke="${a}"/><rect x="1" y="3" width="15" height="10" rx="2" fill="${b}" stroke="${a}"/><rect x="1" y="21" width="15" height="10" rx="2" fill="${b}" stroke="${a}"/><rect x="32" y="12" width="15" height="10" rx="2" fill="${b}" stroke="${a}"/>`;
  else if (k === 'block')
    g = `<path d="M2 17H49" stroke="${a}"/><rect x="9" y="6" width="33" height="22" rx="3" stroke="${a}" fill="${b}"/><path d="M17 15H34M20 19H31" stroke="${a}"/>`;
  else if (k === 'operator')
    g = `<circle cx="25" cy="17" r="13" fill="#DBEFEA" stroke="#388573"/><path d="M19 17H31M25 11V23" stroke="#388573" stroke-width="1.7"/>`;
  else if (k === 'text' || k === 'math')
    g = `<text x="25" y="25" font-size="25" fill="${a}" text-anchor="middle" font-family="Georgia" font-style="${k === 'text' ? 'normal' : 'italic'}">${k === 'text' ? 'Aa' : 'ƒx'}</text>`;
  else if (k === 'ellipse') g = `<ellipse cx="25" cy="17" rx="17" ry="12" fill="${b}" stroke="${a}"/>`;
  else g = `<rect x="9" y="6" width="33" height="22" fill="${b}" stroke="${a}"/>`;
  return `<svg viewBox="0 0 51 34">${g}</svg>`;
}

const Palette = (() => {
  const pageSize = 32;
  const section = $('#left section');
  const special = { __proto__: null, favorites: '我的收藏', recent: '最近使用' };
  let group = '',
    source = '',
    page = 0,
    signature = '',
    painted = '',
    lastScroll = 0;
  let groups = new Map(),
    all = [],
    normalized = new Map();
  const format = (n) => n.toLocaleString('en-US');
  const fold = (s) =>
    s
      .normalize('NFKC')
      .toLowerCase()
      .replace(/[\s_.\-/]+/g, '');
  const matches = (c, tokens) => {
    if (!tokens.length) return true;
    if (!normalized.has(c.type))
      normalized.set(c.type, fold([c.label, c.type, c.source, c.group, ...c.tags].join(' ')));
    const words = normalized.get(c.type);
    return tokens.every((t) => words.includes(t));
  };
  function index() {
    // The static library lives locally, independently of document updates and installed packs.
    const key = JSON.stringify(state.catalog.map((c) => [c.type, c.digest]));
    if (signature === key) return;
    signature = key;
    groups = new Map();
    all = [...state.catalog, ...ShapeLibrary.items];
    normalized.clear();
    for (const c of all) {
      const category = c.group || c.source || (c.tags.includes('基础') ? '基础图元' : '科研组件');
      if (!groups.has(category)) groups.set(category, []);
      groups.get(category).push(c);
    }
    if (!special[group] && !groups.has(group)) group = source = '';
    if ($('#tiles')) mount();
  }
  const preview = document.createElement('div');
  preview.id = 'shape-preview';
  preview.setAttribute('aria-hidden', 'true');
  preview.hidden = true;
  document.body.appendChild(preview);
  let previewTimer;
  function dismiss() {
    clearTimeout(previewTimer);
    preview.hidden = true;
  }
  function display(e) {
    const target = e.target.closest('[data-tile]');
    if (!target || target.contains(e.relatedTarget)) return;
    dismiss();
    previewTimer = setTimeout(() => {
      if (!target.isConnected || hoverTile || drag || dlg.open) return;
      const c = lib(target.dataset.tile);
      if (!c) return;
      const r = target.getBoundingClientRect();
      const content = target.querySelector('svg')?.outerHTML || thumb(c);
      preview.innerHTML = `<div>${content}</div><b>${esc(c.label)}</b><small>${esc(c.source ? c.source + ' · ' : '')}${c.sizeMm.map(fmt).join(' × ')} mm</small>`;
      preview.hidden = false;
      preview.style.left = section.getBoundingClientRect().right + 8 + 'px';
      preview.style.top =
        Math.max(
          8,
          Math.min(innerHeight - preview.offsetHeight - 8, r.top + r.height / 2 - preview.offsetHeight / 2),
        ) + 'px';
    }, 300);
  }
  section.addEventListener('pointerover', display);
  section.addEventListener('focusin', display);
  for (const event of ['pointerout', 'focusout', 'pointerdown', 'dragstart'])
    section.addEventListener(event, dismiss);
  window.addEventListener('blur', dismiss);

  // Only decode SVGs in and near the visible viewport, even for the category overview.
  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting || !entry.target.isConnected) continue;
        const el = entry.target;
        observer.unobserve(el);
        if (!el.querySelector('svg'))
          el.insertAdjacentHTML('afterbegin', ShapeLibrary.thumb(el.dataset.tile));
      }
    },
    { rootMargin: '130px' },
  );
  function card(c, named) {
    const type = esc(c.type),
      name = esc(c.label),
      saved = state.shapePrefs.favorites.includes(c.type);
    const label = (saved ? '取消收藏' : '收藏') + ' · ' + name;
    const graphic = c.type.startsWith('core.lib-') ? '' : thumb(c);
    return `<div class="shape-slot">
     <button class="tile" draggable="true" data-tile="${type}" aria-label="${name}" aria-description="点击插入，或拖到画板">${graphic}${named ? `<span class="ellipsis">${name}</span>` : ''}</button>
     <button class="star" data-action="favorite" data-favorite="${type}" aria-pressed="${saved}" title="${label}" aria-label="${label}">${icon('star', 13)}</button>
     </div>`;
  }
  function row(items, named = false) {
    return `<div class="group${named ? ' named' : ''}">${items.map((c) => card(c, named)).join('')}</div>`;
  }
  function overview() {
    let html = '';
    for (const [category, items] of groups) {
      const heading = esc(category),
        featured = category === '科研组件';
      const visible = items.slice(0, featured ? 4 : 12);
      const title =
        visible.length === items.length
          ? `<h3>${heading}</h3>`
          : `<button class="more-shapes" data-action="shapeGroup" data-group="${heading}" title="查看全部${heading}"><span class="grow ellipsis">${heading}</span><small>${format(items.length)}</small>${icon('next', 13)}</button>`;
      html += `<div class="shape-group">${title}${row(visible, featured)}</div>`;
    }
    return html;
  }
  function mount() {
    const total = format(all.length);
    const options = [
      ['', `全部分类 · ${total}`],
      ...Array.from(groups, ([name, items]) => [name, `${name} · ${format(items.length)}`]),
      ...Object.entries(special),
    ];
    section.innerHTML = `<div class="catalog-tools"><div class="search">${icon('find', 15)}<input type="search" value="${esc(search)}" id="query" aria-label="搜索组件" placeholder="搜索组件"><kbd>⌘K</kbd></div>
     <div class="catalog-filter"><select id="library-group" aria-label="组件分类">${options.map(([id, name]) => `<option value="${esc(id)}">${esc(name)}</option>`).join('')}</select>
     ${ib('favorites', '我的收藏', 'star')}${ib('recent', '最近使用', 'recent')}</div>
     <select id="library-source" aria-label="组件子分类" hidden></select></div>
     <div id="tiles" aria-label="图形列表"></div>
     <div id="library-pagebar" hidden></div>
     <div class="catalog-links">${button('plugins', '管理插件', 'plugin', 'packlink')}${button('shapeNotices', '图形来源', '', 'packlink')}</div>`;
    $('#tiles').addEventListener('scroll', dismiss);
    painted = '';
  }
  function filters() {
    $('#library-group').value = group;
    for (const mode of Object.keys(special)) {
      const btn = section.querySelector(`[data-action="${mode}"]`);
      btn.setAttribute('aria-pressed', String(mode === group));
    }
    const select = $('#library-source');
    const sources = new Map();
    for (const item of groups.get(group) || []) {
      if (item.source) sources.set(item.source, (sources.get(item.source) || 0) + 1);
    }
    select.hidden = sources.size < 2;
    if (!sources.has(source)) source = '';
    select.innerHTML =
      `<option value="">全部子分类</option>` +
      Array.from(
        sources,
        ([name, n]) => `<option value="${esc(name)}">${esc(name)} · ${format(n)}</option>`,
      ).join('');
    select.value = source;
  }
  function render(resetScroll = false) {
    if (slot !== 'library') return;
    index();
    if (!$('#tiles')) mount();
    const results = $('#tiles'),
      pager = $('#library-pagebar');
    const key = JSON.stringify([
      group,
      source,
      search,
      page,
      state.shapePrefs.favorites,
      group === 'recent' ? state.shapePrefs.recent : [],
    ]);
    if (painted === key) {
      if (resetScroll) results.scrollTop = 0;
      return;
    }
    painted = key;
    dismiss();
    observer.disconnect();
    const scroll = resetScroll ? 0 : results.scrollTop;
    if ($('#query').value !== search) $('#query').value = search;
    filters();
    const tokens = search.trim().split(/\s+/).map(fold).filter(Boolean);
    pager.hidden = true;
    if (!group && !tokens.length) results.innerHTML = overview();
    else {
      const pool = special[group]
        ? state.shapePrefs[group].map(lib).filter(Boolean)
        : groups.get(group) || all;
      const found = pool.filter((c) => (!source || source === c.source) && matches(c, tokens));
      if (tokens.length) {
        const phrase = tokens.join('');
        const rank = (c) => (fold(c.label) === phrase ? 0 : fold(c.label).startsWith(phrase) ? 1 : 2);
        found.sort((a, b) => rank(a) - rank(b));
      }
      const pages = Math.max(1, Math.ceil(found.length / pageSize));
      page = Math.min(page, pages - 1);
      const items = found.slice(page * pageSize, (page + 1) * pageSize);
      const empty = tokens.length
        ? '没有匹配的组件'
        : group === 'favorites'
          ? '移到图形上，点击星标即可收藏。'
          : '插入的组件会显示在这里。';
      results.innerHTML = items.length
        ? `<div class="shape-group"><div class="spread"><h3>${tokens.length ? '搜索结果' : special[group] || '图形'}</h3><small aria-live="polite">${format(found.length)} 项</small></div>${row(items)}</div>`
        : `<div class="palette-empty"><p>${empty}</p>${button('clearFilter', '查看全部分类')}</div>`;
      if (pages > 1) {
        pager.hidden = false;
        pager.innerHTML =
          ib('libPrev', '上一页', 'prev', false, page === 0) +
          `<label><input type="number" id="library-page" aria-label="跳转页码" value="${page + 1}" min="1" max="${pages}"> / ${pages}</label>` +
          ib('libNext', '下一页', 'next', false, page === pages - 1);
      }
    }
    results.scrollTop = scroll;
    for (const el of results.querySelectorAll('[data-tile^="core.lib-"]')) observer.observe(el);
  }
  function browse(category = '', sub = '', query = '') {
    group = category;
    source = sub;
    search = query;
    page = 0;
    render(true);
  }
  function navigate(value) {
    const max = +$('#library-page').max;
    page = Number.isInteger(value) && value > 0 ? Math.min(value, max) - 1 : page;
    $('#library-page').value = page + 1;
    render(true);
  }
  section.addEventListener('change', (e) => {
    const { id, value } = e.target;
    if (id === 'library-group') browse(value, '', search);
    if (id === 'library-source') browse(group, value, search);
    if (id === 'library-page') navigate(Number(value));
  });
  section.addEventListener('input', (e) => {
    if (e.target.id === 'query') browse(group, source, e.target.value);
  });
  function toggle(mode) {
    browse(group === mode ? '' : mode);
  }
  function hide() {
    if ($('#tiles')) lastScroll = $('#tiles').scrollTop;
    observer.disconnect();
    dismiss();
    section.classList.remove('component-panel');
  }
  function show() {
    section.classList.add('component-panel');
    const restore = !$('#tiles');
    render();
    if (restore) $('#tiles').scrollTop = lastScroll;
  }
  return { render, browse, toggle, navigate, hide, show, step: (delta) => navigate(page + 1 + delta) };
})();

function library() {
  const el = $('#left section'),
    scroll = el.scrollTop;
  if (slot === 'layers') {
    Palette.hide();
    el.innerHTML = `<h3>画板 01</h3><div class="layers">${
      [...objs()]
        .reverse()
        .map(
          (n) =>
            `<button class="layer ${state.selected.includes(n.id) ? 'on' : ''}" data-select="${n.id}">${icon(symbol(n), 16)}<span class="grow ellipsis">${esc(n.from ? '端口连线' : n.name)}</span>${n.locked || n.locks?.position ? icon('lock', 13) : ''}</button>`,
        )
        .join('') || '<p>画板为空</p>'
    }</div>`;
    el.scrollTop = scroll;
  } else Palette.show();
}
function field(k, v, label, options = '') {
  return `<input data-field="${k}" type="number" aria-label="${esc(label)}" value="${esc(v)}" ${options}>`;
}
const row = (label, input) => `<label class="param"><span>${label}</span>${input}</label>`;
const chk = (k, label, flag) =>
  `<label class="checkrow"><input type="checkbox" ${flag ? 'checked' : ''} data-lock="${k}">${label}</label>`;
const pair = (k, v, extra = '') =>
  `<label class="box">${k.toUpperCase()}${field(k, v, k, 'step=".1" ' + extra)}</label>`;
const nodeTitle = (n) => (n.from ? '端口连线' : n.name);
function inspector() {
  const el = $('#right section'),
    ns = chosen(),
    n = ns[0],
    b = paper();
  if (panel === 'history') {
    el.innerHTML =
      `${state.proposals.length ? `<div>${button('agent', state.proposals.length + ' 项修改待确认', 'agent', 'primary')}</div>` : ''}
 <div class="spread"><b>修订 ${current().revision}</b><span>${ib('undo', '撤销', 'undo', false, !state.undo)}${ib('redo', '重做', 'redo', false, !state.redo)}</span></div>` +
      [...state.events]
        .reverse()
        .map((e) => {
          const k = Object.values(e.diff).flat().find(find);
          return `<div class="hist" ${k ? `data-select="${k}"` : ''}><div class="spread"><b>${esc(e.label)}</b><small>v${e.revision}</small></div><p>${esc(e.author)} · ${k ? esc(nodeTitle(find(k))) : '画板'}</p></div>`;
        })
        .join('') +
      (state.events.length ? '' : '<div><p>本次打开后还没有修改。</p></div>');
    return;
  }
  let html = '';
  if (!n) {
    html = `<div class="block"><h3>画板 01</h3>${row('宽度 · mm', field('widthMm', b.widthMm, '画板宽度', 'step=".1"'))}${row('高度 · mm', field('heightMm', b.heightMm, '画板高度', 'step=".1"'))}</div>
 <div class="block"><h3>图稿</h3><p>${current().nodes.length} 个对象 · ${current().edges.length} 条连线</p>${button('rename', '修改工程名称', 'edit')}${button('check', '检查图稿', 'check')}</div>
 <div><p>点选画板中的图形以修改属性。按住 Shift 点选多个对象。</p></div>`;
  } else if (ns.length > 1) {
    html = `<div class="block"><h3>已选 ${ns.length} 个对象</h3><div class="twocol">${button('alignX', '左对齐')}${button('alignY', '顶对齐')}</div>${button('duplicate', '复制对象', 'duplicate')}${button('delete', '删除选中项', 'trash', 'secondary danger')}</div>`;
  } else {
    const def = lib(n.type),
      missing = n.snapshot && def?.digest !== n.snapshot.digest;
    const locked = n.locked || n.locks?.position,
      disabled = n.locks?.params || missing ? 'disabled' : '',
      styleOff = n.locks?.style || missing ? 'disabled' : '';
    html = `<div class="titlebox"><div class="symbol">${icon(symbol(n), 21)}</div><div class="grow"><div class="ellipsis"><b>${esc(nodeTitle(n))}</b></div><small class="ellipsis">${esc(n.from ? '正交路径' : def?.source || (missing ? '已保存快照' : n.type))}</small></div>${n.from ? '' : ib('renameNode', '重命名对象', 'edit')}</div>`;
    if (missing)
      html += `<div><p class="warn">原插件未安装，正在使用已保存的快照。重新安装相同版本可恢复参数编辑。</p></div>`;
    if (n.from) {
      html += `<div class="block"><h3>连接路径</h3><p>${esc(find(n.from[0]).name)} → ${esc(find(n.to[0]).name)}</p>${chk('position', '固定整条连线', n.locked)}<p>${n.points.length ? '手动折点 · ' + n.points.length : '自动布线'}。拖动线段可添加折点。</p>${n.points.map(([x, y], i) => `<div class="twocol">${pair('x' + i, x, locked ? 'disabled' : '')}${pair('y' + i, y, locked ? 'disabled' : '')}</div>`).join('')}${button('bend', '添加折点', 'plus', 'secondary', '', locked ? 'disabled' : '')}${button('route', '恢复自动布线', 'connect', 'secondary', '', !n.points.length || locked ? 'disabled' : '')}</div>`;
    } else {
      const p = n.params,
        s = n.overrides;
      let fields = '';
      if ('count' in p) {
        const { count, highlight } = p;
        fields = `${row('总格数', field('count', count, '总格数', disabled))}${row('末端高亮数', field('highlight', highlight, '末端高亮数', disabled))}${row('普通格数', `<span class="derived" id="normal">${count - highlight}</span>`)}
 <div class="stripmini">${Array.from({ length: count }, (_, i) => `<i style="background:${i < count - highlight ? s.fill || G.pale : s.accent || G.blue}"></i>`).join('')}</div><small class="summary">普通格数由总格数减去高亮数得到</small>`;
      }
      if (n.type === 'core.matrix')
        fields = [
          ['layers', '层数'],
          ['rows', '展示行数'],
          ['columns', '展示列数'],
        ]
          .map(([k, l]) => row(l, field(k, p[k], l, disabled)))
          .join('');
      if ('text' in p || 'title' in p) {
        const k = 'text' in p ? 'text' : 'title';
        fields =
          `<label>${n.type === 'core.math' ? 'TeX 源式' : '文字内容'}<input style="margin-top:7px" data-field="${k}" value="${esc(p[k])}" ${disabled}></label>` +
          (n.type === 'core.math' ? '<small>支持上下标、常用希腊字母及 \\frac{a}{b}</small>' : '');
      }
      if (n.type === 'core.operator')
        fields += row('输入端口', field('inputCount', p.inputCount, '输入端口', disabled));
      if (fields)
        html += `<div class="block"><div class="spread"><h3>组件参数</h3>${button('lockParams', '', n.locks.params ? 'lock' : 'unlock', 'small' + (n.locks.params ? ' on' : ''), n.locks.params ? '解锁参数' : '锁定参数')}</div>${fields}</div>`;
      const { x, y, w, h } = n.frameMm,
        off = locked ? 'disabled' : '',
        fixed = locked || n.snapshot ? 'disabled' : '';
      html += `<div class="block"><div class="spread"><h3>位置与尺寸</h3><small>mm</small></div><div class="twocol">${pair('x', x, off)}${pair('y', y, off)}${pair('w', w, fixed)}${pair('h', h, fixed)}</div>${chk('position', '固定位置和尺寸', locked)}</div>`;
      const isText = ['core.text', 'core.math'].includes(n.type),
        key = isText ? 'ink' : 'accent',
        base = s[key] || (isText ? G.ink : G.blue);
      const colors = [G.blue, '#267F76', '#BE673E', '#7654AD', '#AA476B', G.ink, '#15191F'];
      if (!missing && def?.kind !== 'illustration')
        html += `<div class="block"><div class="spread"><h3>外观</h3>${button('lockStyle', '', n.locks.style ? 'lock' : 'unlock', 'small' + (n.locks.style ? ' on' : ''), '锁定或解锁外观')}</div><h4>${isText ? '文字颜色' : '强调色'}</h4><div class="colors">${colors.map((c) => `<button title="${c}" data-color="${c}" data-key="${key}" class="${c === base ? 'active' : ''}" style="background:${c}" ${styleOff}></button>`).join('')}</div>${isText || 'title' in p || n.type === 'core.strip' ? row('字号 · pt', field('size', s.size || 8, '字号', 'step=".5" ' + styleOff)) : ''}</div>`;
    }
    html += `<div class="actionicons">${n.from ? '' : button('duplicate', '复制', 'duplicate', 'padded')}${button('delete', '删除', 'trash', 'padded danger')}</div>`;
  }
  el.innerHTML = html;
}

function draw(d = current()) {
  const b = d.boards[0],
    zoom = 1 / unit,
    h = 4 * zoom;
  canvas.setAttribute('viewBox', `0 0 ${b.widthMm} ${b.heightMm}`);
  $('#caption').innerHTML = `<span>画板 01</span><span>${b.widthMm} × ${b.heightMm} mm</span>`;
  const active = tool === 'connect',
    sel = state.selected;
  const selected = [],
    nodes = new Map(d.nodes.map((n) => [n.id, n]));
  const hit = (id) => `data-id="${id}"`;
  const knob = (x, y, k, attrs = '') =>
    `<circle class="knob" ${k ? hit(k) : ''} ${attrs} cx="${x}" cy="${y}" r="${h}" stroke="#2765EC" stroke-width="${1.5 * zoom}" fill="white"/>`;
  let html = '<g stroke-linejoin="round">';
  for (const e of d.edges) {
    const [path, arrow] = G.edgeParts(d, e);
    if (sel.includes(e.id)) path.stroke = arrow.fill = '#2765EC';
    html +=
      primitive(path) +
      primitive(arrow) +
      `<path class="edge" ${hit(e.id)} d="${path.d}" fill="none" stroke="transparent" stroke-width="${13 * zoom}" aria-label="端口连线"/>`;
    if (sel.includes(e.id)) {
      const pts = G.route(d, e),
        a = pts[0],
        z = pts.at(-1);
      selected.push(
        knob(...a),
        knob(...z),
        ...e.points.map(([x, y], i) => knob(x, y, e.id, `data-point="${i}"`)),
      );
    }
  }
  for (const key of d.order) {
    const n = nodes.get(key),
      { x, y, w, h: ht } = n.frameMm;
    const rect = `x="${x}" y="${y}" width="${w}" height="${ht}"`;
    html += `<g ${hit(key)} class="${n.locks.position ? 'locked' : ''}" role="img" aria-label="${esc(n.name)}"><rect ${rect} fill="transparent"/>${G.nodeParts(n).map(primitive).join('')}</g>`;
    if (sel.includes(key) && !active) {
      const pad = 3 * zoom;
      selected.push(
        `<rect x="${x - pad}" y="${y - pad}" width="${w + 2 * pad}" height="${ht + 2 * pad}" fill="none" stroke="#286BEB" stroke-width="${1.3 * zoom}" pointer-events="none" ${n.locks.position ? 'stroke-dasharray="1 1"' : ''}/>`,
      );
      if (!n.locks.position)
        for (const i of [0, 1])
          for (const j of [0, 1])
            selected.push(
              `<rect ${hit(key)} ${!n.snapshot ? `data-resize="${i}${j}" style="cursor:${i === j ? 'nwse' : 'nesw'}-resize"` : ''} x="${x + (i ? w + pad : -pad) - h * 0.8}" y="${y + (j ? ht + pad : -pad) - h * 0.8}" width="${h * 1.6}" height="${h * 1.6}" rx="${zoom}" fill="#fff" stroke="#286BEB" stroke-width="${zoom * 1.25}"/>`,
            );
    }
    if (active)
      for (const p of G.ports(n)) {
        const compatible =
          (!from && p.direction !== 'in') || (from && p.direction !== 'out' && from[0] !== n.id);
        const [px, py] = G.endpoint(n, p.id, p.direction);
        selected.push(
          `<circle data-port="${esc(p.id)}" ${hit(key)} data-ok="${!!compatible}" cx="${px}" cy="${py}" r="${h * 1.55}" fill="${compatible ? '#2A68EE' : '#BFCBDD'}" stroke="white" stroke-width="${zoom * 1.8}"><title>${esc(p.id)} · ${compatible ? '可连接' : '方向不匹配'}</title></circle>`,
        );
      }
  }
  canvas.innerHTML = html + selected.join('') + '</g>';
  GridView.highlight(selectionBounds(d, sel), unit);
}

function setSnapping(on) {
  state.snapEnabled = on;
  const control = $('[data-action="snap"]');
  control?.setAttribute('aria-checked', String(on));
  refreshPreview();
}

function gridStep(bypass) {
  return state.gridPrefs.snap && !bypass ? state.gridPrefs.step : 0;
}

function refreshPreview() {
  if (drag?.raw) previewDrag(drag);
  if (hoverTile && placementPointer) previewTile();
}

function setGridPrefs(prefs) {
  const reflow = prefs.rulers !== state.gridPrefs.rulers;
  state.gridPrefs = prefs;
  GridView.controls(prefs);
  if (reflow && autofit) fit();
  else position();
  refreshPreview();
}

function markGrid(axes, x, y, bypass) {
  $('[data-action="gridSnap"]').classList.toggle('bypassed', state.gridPrefs.snap && bypass);
  if (!axes?.length) return;
  const lines = (axes.includes('x') ? 'M0 -11V11' : '') + (axes.includes('y') ? 'M-11 0H11' : '');
  canvas.insertAdjacentHTML(
    'beforeend',
    `<g id="grid-marker" aria-hidden="true" transform="translate(${x} ${y}) scale(${1 / unit})" stroke="#1764DA" stroke-width="1.5">
       <path d="${lines}"/><circle r="3.1" fill="white"/>
     </g>`,
  );
}
function selectionBounds(d, ids, movingOnly = false) {
  const frames = d.nodes
    .filter((n) => ids.includes(n.id) && (!movingOnly || !n.locks?.position))
    .map((n) => n.frameMm);
  return frames.length ? Alignment.bounds(frames) : null;
}

function clearGuides() {
  $('#grid-marker')?.remove();
  $('[data-action="gridSnap"]')?.classList.remove('bypassed');
  $('#snap-guides')?.remove();
  $('#placement')?.remove();
  $('[data-action="snap"]')?.classList.remove('bypassed');
}

// Guides belong to the interaction layer. They never enter G.scene or a document transaction.
function showGuides(guides, bypass) {
  $('#snap-guides')?.remove();
  $('[data-action="snap"]')?.classList.toggle('bypassed', state.snapEnabled && bypass);
  if (!guides.length) return;
  const color = '#D31A75';
  const line = (x1, y1, x2, y2, attr = '') => `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" ${attr}/>`;
  const label = (x, y, size) => {
    const text = fmt(size) + ' mm',
      w = 12 + text.length * 6.3;
    x = Math.max(w / 2 + 2, Math.min(paper().widthMm * unit - w / 2 - 2, x));
    y = Math.max(11, Math.min(paper().heightMm * unit - 11, y));
    return `<g data-gap="${size}" stroke="none"><rect x="${x - w / 2}" y="${y - 9}" width="${w}" height="18" rx="4" fill="${color}"/><text x="${x}" y="${y + 3.8}" text-anchor="middle" font-size="11" font-weight="500" fill="white">${text}</text></g>`;
  };
  let strokes = '',
    badges = '';
  for (const g of guides) {
    const horizontal = g.axis === 'x';
    const segment = (a, b, c, d, attr) => (horizontal ? line(a, b, c, d, attr) : line(b, a, d, c, attr));
    const min = g.lo * unit,
      max = g.hi * unit;
    if (g.kind === 'align') {
      const at = g.at * unit;
      strokes += segment(at, min - 5, at, max + 5, g.center ? 'stroke-dasharray="5 3"' : '');
      for (const v of [min, max])
        strokes += segment(at - 3, v - 3, at + 3, v + 3) + segment(at - 3, v + 3, at + 3, v - 3);
    } else {
      const dir = max + (horizontal ? 40 : 82) < g.extent * unit ? 1 : -1;
      const base = dir === 1 ? max : min;
      const rail = base + dir * 12;
      const badgeOffset = dir * (horizontal ? 14 : 36);
      for (const [u, v] of g.ranges) {
        const a = u * unit,
          b = v * unit,
          mid = (a + b) / 2;
        strokes += segment(a, rail, b, rail);
        for (const end of [a, b]) strokes += segment(end, base + dir * 5, end, rail + dir * 4);
        if (b - a > 14) {
          for (const [x, sign] of [
            [a, 1],
            [b, -1],
          ])
            strokes +=
              segment(x + 4 * sign, rail - 2.5, x, rail) + segment(x + 4 * sign, rail + 2.5, x, rail);
        }
        badges += horizontal
          ? label(mid, rail + badgeOffset, g.size)
          : label(rail + badgeOffset, mid, g.size);
      }
    }
  }
  canvas.insertAdjacentHTML(
    'beforeend',
    `<g id="snap-guides" aria-hidden="true" transform="scale(${1 / unit})" fill="none" stroke="${color}" stroke-width="1.15">${strokes}${badges}</g>`,
  );
}

function previewMove(t) {
  const { dx, dy, guides, gridAxes } = Alignment.move(
    current(),
    t.ids,
    t.raw.dx,
    t.raw.dy,
    unit,
    state.snapEnabled && !t.option,
    gridStep(t.option),
  );
  const doc = G.clone(current());
  t.ops = dx === 0 && dy === 0 ? [] : movement(doc, t.ids, dx, dy);
  clearGuides();
  try {
    draw(doc);
    showGuides(guides, t.option);
    const f = gridAxes && selectionBounds(doc, t.ids, true);
    markGrid(gridAxes, f?.x, f?.y, t.option);
  } catch {
    // Leave blocked routing to the document service so a rejected drop stays atomic.
  }
}

// Use the same content bounds for a library drag preview and its final insertion.
// A template's blank board margin is not part of the movable selection.
function tilePosition(type, xy, bypass) {
  const c = lib(type);
  if (!c) return;
  let shape = { x: 0, y: 0, w: c.sizeMm[0], h: c.sizeMm[1] };
  if (c.kind === 'template') {
    const prefix = type.split('/')[0] + '/';
    const frames = c.definition.nodes.map((n) => {
      const [w, h] = lib(n.type.replace(/^self:/, prefix)).sizeMm;
      return { x: n.atMm[0], y: n.atMm[1], w, h };
    });
    if (!frames.length) return;
    shape = Alignment.bounds(frames);
  }
  const { w, h } = shape,
    b = paper();
  const x = Math.max(0, Math.min(xy[0] - w / 2, b.widthMm - w));
  const y = Math.max(0, Math.min(xy[1] - h / 2, b.heightMm - h));
  const result = Alignment.insert(
    current(),
    { x, y, w, h },
    unit,
    state.snapEnabled && !bypass,
    gridStep(bypass),
  );
  const atMm = [G.round(result.x - shape.x), G.round(result.y - shape.y)];
  return { ...result, w, h, atMm };
}
let placementPointer = null;
function previewTile() {
  clearGuides();
  const { xy, option } = placementPointer;
  const result = tilePosition(hoverTile, xy, option);
  if (!result) return;
  const { x, y, w, h, guides } = result;
  canvas.insertAdjacentHTML(
    'beforeend',
    `<rect id="placement" aria-hidden="true" x="${x}" y="${y}" width="${w}" height="${h}" stroke="#2864E5" stroke-width="${1.5 / unit}" stroke-dasharray="${5 / unit} ${3 / unit}" fill="#2864E5" fill-opacity=".08"/>`,
  );
  showGuides(guides, option);
  markGrid(result.gridAxes, x, y, option);
}
function endTile() {
  placementPointer = null;
  hoverTile = null;
  clearGuides();
}

function optionChange(e) {
  if (e.key !== 'Alt') return;
  const option = e.type === 'keydown';
  if (drag?.raw && option !== drag.option) {
    drag.option = option;
    previewDrag(drag);
  }
  if (hoverTile && placementPointer && option !== placementPointer.option) {
    placementPointer.option = option;
    previewTile();
  }
}
document.addEventListener('keydown', optionChange);
document.addEventListener('keyup', optionChange);

const inset = () => (state.gridPrefs.rulers ? GridView.size : 0);
function position() {
  const b = paper(),
    w = b.widthMm * unit,
    h = b.heightMm * unit;
  Object.assign(board.style, {
    width: w + 'px',
    height: h + 'px',
    left: (desk.clientWidth + inset() - w) / 2 + pan[0] + 'px',
    top: (desk.clientHeight + inset() - h) / 2 + pan[1] + 6 + 'px',
  });
  GridView.render(state.gridPrefs, b, unit);
  if (desktopUI) desktopUI.zoom(unit);
  else if ($('#scale')) $('#scale').textContent = Math.round(((unit * 25.4) / 96) * 100) + '%';
}
function fit() {
  if (!state) return;
  unit = Math.max(
    0.1,
    Math.min(
      (desk.clientWidth - inset() - 86) / paper().widthMm,
      (desk.clientHeight - inset() - 112) / paper().heightMm,
      14,
    ),
  );
  pan = [0, 0];
  autofit = true;
  position();
  draw();
}
function zoom(z, x, y) {
  const r = desk.getBoundingClientRect(),
    next = Math.max(0.1, Math.min(45, z));
  [x, y].forEach((v, i) => {
    const offset = v == null ? 0 : v - inset() / 2 - (i ? r.top + r.height / 2 + 6 : r.left + r.width / 2);
    pan[i] = offset + ((pan[i] - offset) * next) / unit;
  });
  unit = next;
  autofit = false;
  position();
  draw();
}
function pointer(e) {
  const r = board.getBoundingClientRect();
  return [(e.clientX - r.left) / unit, (e.clientY - r.top) / unit].map(G.round);
}
function setTool(k) {
  tool = k;
  from = null;
  desk.classList.toggle('hand', k === 'hand' || space);
  desk.classList.toggle('connect', k === 'connect');
  $('#hint').hidden = k !== 'connect';
  $('#hint').textContent = '点选蓝色输出端口，再选择输入端口 · Esc 退出';
  frame();
  draw();
}
function insert(type, xy, bypass = false) {
  const c = lib(type),
    b = paper();
  if (!c) return;
  if (xy) {
    const location = tilePosition(type, xy, bypass);
    if (location)
      edit(
        [{ op: c.kind === 'template' ? 'template.insert' : 'node.create', type, atMm: location.atMm }],
        '拖入' + c.label,
      );
    return;
  }
  if (c.kind === 'template') {
    edit([{ op: 'template.insert', type, atMm: [0, 0] }], '插入模板');
    return;
  }
  const [w, h] = c.sizeMm;
  let [x, y] = xy || [b.widthMm / 2, b.heightMm / 2];
  x -= w / 2;
  y -= h / 2;
  if (!xy) {
    const overlaps = (x, y) =>
      current().nodes.some((n) => {
        const f = n.frameMm;
        return x < f.x + f.w + 2 && x + w + 2 > f.x && y < f.y + f.h + 2 && y + h + 2 > f.y;
      });
    if (overlaps(x, y))
      outer: for (let j = 5; j + h < b.heightMm - 2; j += 4)
        for (let i = 5; i + w < b.widthMm - 2; i += 4)
          if (!overlaps(i, j)) {
            x = i;
            y = j;
            break outer;
          }
  }
  const atMm = [Math.max(0, Math.min(x, b.widthMm - w)), Math.max(0, Math.min(y, b.heightMm - h))].map(
    G.round,
  );
  edit([{ op: 'node.create', type, atMm }], '插入' + c.label);
}
function changeField(e) {
  const el = e.target,
    k = el.dataset.field;
  if (!k || !state) return;
  const n = chosen()[0],
    id = n?.id,
    v = el.type === 'number' ? el.valueAsNumber : el.value;
  if (el.type === 'number' && !Number.isFinite(v)) {
    inspector();
    tip('请填写有效的数字', true);
    return;
  }
  let op;
  if (['widthMm', 'heightMm'].includes(k)) op = { op: 'board.setSize', patch: { [k]: v } };
  else if (!n) return;
  else if (n.from) {
    const points = G.clone(n.points);
    points[+k.slice(1)][k[0] === 'x' ? 0 : 1] = v;
    op = { op: 'edge.setWaypoints', id, points };
  } else if (['x', 'y'].includes(k))
    op = { op: 'node.move', id, atMm: [k === 'x' ? v : n.frameMm.x, k === 'y' ? v : n.frameMm.y] };
  else if (['w', 'h'].includes(k)) op = { op: 'node.resize', id, patch: { [k]: v } };
  else if (k === 'size') op = { op: 'style.patch', id, patch: { size: v } };
  else op = { op: 'node.setParams', id, patch: { [k]: v } };
  edit([op], ['count', 'highlight'].includes(k) ? '调整采样区间' : '修改属性');
}
document.addEventListener('change', (e) => {
  if (e.target.id === 'rulers-visible') post('gridPrefs', { rulers: e.target.checked });
  else if (e.target.id === 'grid-visible') post('gridPrefs', { visible: e.target.checked });
  else if (e.target.id === 'grid-step') post('gridPrefs', { step: Number(e.target.value) });
  else if (e.target.dataset.lock)
    edit(
      [{ op: 'lock.patch', id: state.selected[0], patch: { [e.target.dataset.lock]: e.target.checked } }],
      '修改位置锁',
    );
  else if (e.target.id === 'format') $('#ppi').hidden = e.target.value !== 'png';
  else changeField(e);
});
document.addEventListener('input', (e) => {
  const t = e.target;
  if (['highlight', 'count'].includes(t.dataset.field)) {
    const count = $('[data-field="count"]').valueAsNumber,
      highlight = $('[data-field="highlight"]').valueAsNumber;
    if (
      Number.isInteger(count) &&
      Number.isInteger(highlight) &&
      count >= 1 &&
      count <= 100 &&
      highlight >= 0 &&
      highlight <= count
    ) {
      $('#normal').textContent = count - highlight;
      const doc = G.clone(current()),
        n = doc.nodes.find((n) => n.id === state.selected[0]);
      n.params = { count, highlight };
      G.refresh(n, lib(n.type));
      draw(doc);
    } else $('#normal').textContent = '—';
  }
});
document.addEventListener('dragstart', (e) => {
  const tile = e.target.closest('[data-tile]');
  if (tile) {
    hoverTile = tile.dataset.tile;
    e.dataTransfer.setData('text/plain', hoverTile);
    e.dataTransfer.effectAllowed = 'copy';
  }
});
document.addEventListener('dragend', endTile);
desk.addEventListener('dragleave', (e) => {
  if (hoverTile && !desk.contains(e.relatedTarget)) {
    placementPointer = null;
    clearGuides();
  }
});
desk.addEventListener('dragover', (e) => {
  if (hoverTile) {
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
    placementPointer = { xy: pointer(e), option: e.altKey };
    previewTile();
  }
});
desk.addEventListener('drop', (e) => {
  e.preventDefault();
  if (hoverTile) {
    insert(hoverTile, pointer(e), e.altKey);
    endTile();
  }
});
document.addEventListener('pointerdown', (e) => {
  if (!menu.contains(e.target)) menu.hidden = true;
  const parent = e.target.closest('.resize')?.parentElement;
  if (parent) drag = { mode: 'panel', client: e.clientX, width: parent.offsetWidth, side: parent.id };
});
desk.addEventListener('pointerdown', (e) => {
  if (e.button !== 0 || !state || e.target.closest('.ruler,#ruler-corner')) return;
  desk.focus();
  menu.hidden = true;
  const obj = e.target.closest('[data-id]'),
    key = obj?.dataset.id,
    n = find(key),
    start = pointer(e);
  if (tool === 'connect' && !space) {
    if (!obj?.dataset.port || obj.dataset.ok !== 'true') {
      tip('请选择方向匹配的蓝色端口');
      return;
    }
    const ref = [key, obj.dataset.port];
    if (!from) {
      from = ref;
      draw();
      $('#hint').textContent = '选择蓝色输入端口 · Esc 退出';
    } else {
      edit([{ op: 'edge.connect', from, to: ref }], '连接端口');
      setTool('pointer');
    }
    return;
  }
  const base = { start, px: [e.clientX, e.clientY], revision: current().revision };
  if (space || tool === 'hand') {
    drag = { ...base, mode: 'pan', pan: [...pan] };
    desk.classList.add('dragging');
    return;
  }
  if (!n) {
    drag = { ...base, mode: 'box', add: e.shiftKey };
    return;
  }
  const ids = state.selected.includes(key) ? state.selected : [key];
  if (e.shiftKey) {
    select(state.selected.includes(key) ? state.selected.filter((k) => k !== key) : [...state.selected, key]);
    return;
  }
  if (!state.selected.includes(key)) select([key]);
  panel = 'props';
  if (n.locked || n.locks?.position) return;
  drag = {
    ...base,
    mode: n.from ? 'edge' : obj.dataset.resize ? 'resize' : 'move',
    key,
    ids,
    point: obj.dataset.point,
    corner: obj.dataset.resize,
  };
  post('busy', { id: key });
});
function movement(doc, keys, dx, dy) {
  return doc.nodes
    .filter((n) => keys.includes(n.id) && !n.locks.position)
    .map((n) => {
      const { x, y } = n.frameMm;
      n.frameMm.x = G.round(x + dx);
      n.frameMm.y = G.round(y + dy);
      return { op: 'node.move', id: n.id, atMm: [n.frameMm.x, n.frameMm.y] };
    });
}
window.addEventListener('pointermove', (e) => {
  if (!drag) return;
  const t = drag;
  if (t.mode === 'panel') {
    const w = t.width + (e.clientX - t.client) * (t.side === 'left' ? 1 : -1);
    document.documentElement.style.setProperty(
      '--' + t.side,
      Math.max(t.side === 'left' ? 195 : 244, Math.min(w, 360)) + 'px',
    );
    return;
  }
  const ux = e.clientX - t.px[0],
    uy = e.clientY - t.px[1];
  if (!t.moved && Math.hypot(ux, uy) < 2) return;
  t.moved = true;
  if (t.mode === 'pan') {
    pan = [t.pan[0] + ux, t.pan[1] + uy];
    autofit = false;
    position();
    return;
  }
  const end = pointer(e),
    dx = G.round(ux / unit),
    dy = G.round(uy / unit);
  if (t.mode === 'box') {
    const [x, y] = t.start;
    $('#marquee')?.remove();
    canvas.insertAdjacentHTML(
      'beforeend',
      `<rect id="marquee" x="${Math.min(x, end[0])}" y="${Math.min(y, end[1])}" width="${Math.abs(dx)}" height="${Math.abs(dy)}" fill="#326DED" fill-opacity=".08" stroke="#326DED" stroke-width="${1 / unit}"/>`,
    );
    const x0 = Math.min(x, end[0]),
      x1 = Math.max(x, end[0]),
      y0 = Math.min(y, end[1]),
      y1 = Math.max(y, end[1]);
    t.box = current()
      .nodes.filter((n) => {
        const f = n.frameMm;
        return dx >= 0
          ? f.x >= x0 && f.x + f.w <= x1 && f.y >= y0 && f.y + f.h <= y1
          : f.x < x1 && f.x + f.w > x0 && f.y < y1 && f.y + f.h > y0;
      })
      .map((n) => n.id);
    return;
  }
  t.raw = { dx, dy, end };
  t.option = e.altKey;
  previewDrag(t);
});

function previewDrag(t) {
  if (t.mode === 'move') return previewMove(t);
  const doc = G.clone(current());
  const step = gridStep(t.option);
  let xy;
  if (t.mode === 'edge') {
    const line = doc.edges.find((n) => n.id === t.key);
    if (!line) return;
    xy = Alignment.point(t.raw.end, step, paper());
    if (t.point != null) line.points[+t.point] = xy;
    else line.points.push(xy);
    t.ops = [{ op: 'edge.setWaypoints', id: t.key, points: line.points }];
  } else {
    const n = doc.nodes.find((n) => n.id === t.key);
    if (!n) return;
    const f = n.frameMm,
      [right, bottom] = t.corner.split('').map(Number);
    // Drag handles sit outside the artwork; quantize the actual moving corner.
    const x = f.x + (right ? f.w : 0),
      y = f.y + (bottom ? f.h : 0);
    xy = Alignment.point([G.round(x + t.raw.dx), G.round(y + t.raw.dy)], step, paper());
    const dx = xy[0] - x,
      dy = xy[1] - y;
    if (!right) f.x = xy[0];
    if (!bottom) f.y = xy[1];
    f.w = G.round(f.w + (right ? dx : -dx));
    f.h = G.round(f.h + (bottom ? dy : -dy));
    if (f.w <= 0 || f.h <= 0) return;
    t.ops = [
      { op: 'node.move', id: n.id, atMm: [f.x, f.y] },
      { op: 'node.resize', id: n.id, patch: { w: f.w, h: f.h } },
    ];
  }
  try {
    draw(doc);
    markGrid(step ? ['x', 'y'] : [], ...xy, t.option);
  } catch {}
}

function drop(cancel = false) {
  if (!drag) return;
  const t = drag;
  drag = null;
  clearGuides();
  desk.classList.remove('dragging');
  $('#marquee')?.remove();
  if (t.mode === 'box' && !cancel) select([...new Set([...(t.add ? state.selected : []), ...(t.box || [])])]);
  if (['edge', 'move', 'resize'].includes(t.mode)) {
    if (!cancel && t.ops?.length)
      post('edit', {
        revision: t.revision,
        ops: t.ops,
        label: t.mode === 'edge' ? '调整连线折点' : t.mode === 'resize' ? '调整尺寸' : '移动对象',
      });
    else draw();
    post('busy', { id: null });
  }
}
window.addEventListener('pointerup', (e) => {
  if (tool === 'connect' && from) {
    const end = document.elementFromPoint(e.clientX, e.clientY)?.closest('[data-port]');
    if (end?.dataset.ok === 'true' && end.dataset.id !== from[0]) {
      edit([{ op: 'edge.connect', from, to: [end.dataset.id, end.dataset.port] }], '连接端口');
      setTool('pointer');
    }
  }
  drop();
});
window.addEventListener('pointercancel', () => drop(true));
window.addEventListener('blur', () => {
  drop(true);
  endTile();
  space = false;
  desk.classList.toggle('hand', tool === 'hand');
});
desk.addEventListener(
  'wheel',
  (e) => {
    e.preventDefault();
    if (e.ctrlKey || e.metaKey) zoom(unit * Math.exp(-e.deltaY * 0.008), e.clientX, e.clientY);
    else {
      pan[0] -= e.deltaX;
      pan[1] -= e.deltaY;
      autofit = false;
      position();
    }
  },
  { passive: false },
);
let startUnit;
desk.addEventListener('gesturestart', (e) => {
  e.preventDefault();
  startUnit = unit;
});
desk.addEventListener('gesturechange', (e) => {
  e.preventDefault();
  zoom(startUnit * e.scale, e.clientX, e.clientY);
});
desk.addEventListener('dblclick', (e) => {
  const k = e.target.closest('[data-id]')?.dataset.id;
  if (k) focusInspector();
});
function focusInspector() {
  panel = 'props';
  heldRight = true;
  $('#right').hidden = false;
  frame();
  inspector();
  const t = $('#right [data-field]');
  if (t) {
    t.focus();
    t.select();
  }
}
function smallScreen() {
  if (!heldLeft) $('#left').hidden = innerWidth < 1170;
  if (!heldRight) $('#right').hidden = innerWidth <= 1000;
}
window.addEventListener('resize', smallScreen);
new ResizeObserver(() => {
  if (state) {
    if (autofit) fit();
    else position();
  }
}).observe(desk);

function show(type, title, body, actions = '') {
  dialogType = type;
  dlg.innerHTML = `<div class="spread"><h2>${esc(title)}</h2>${ib('close', '关闭')}</div><div class="body">${body}</div><div id="problem" role="alert"></div>${actions ? `<div class="foot">${actions}</div>` : ''}`;
  if (!dlg.open) dlg.showModal();
}
const cancel = () => button('close', '取消', '', 'padded');
function candidate(doc) {
  const { width, height, parts } = G.scene(doc);
  return (
    '<svg aria-label="图稿预览" style="background:white;width:100%;max-height:235px;border:1px solid #dde3ec;margin-top:6px;font-family:Helvetica Neue,PingFang SC,sans-serif" viewBox="0 0 ' +
    width +
    ' ' +
    height +
    '" stroke-linejoin="round">' +
    parts.map(primitive).join('') +
    '</svg>'
  );
}
function agents() {
  const ns = chosen();
  const description = ns.length
    ? `仅限 ${ns.length} 个选中对象 · ${ns
        .slice(0, 3)
        .map((n) => esc(nodeTitle(n)))
        .join('、')}`
    : objs().length
      ? '当前没有选区，无法改动已有图形'
      : '空白画板 · 允许新增对象';
  const pending = state.pending
    .map(
      (client) =>
        `<div class="card"><b>${esc(client)} 请求连接</b><small>进程来源未验证 · ${esc(current().title)}</small><p>${description}</p><select aria-label="访问方式"><option value="preview">预览后确认</option><option value="read">只读</option><option value="apply">受限直改</option></select><div class="row">${button('deny', '拒绝', '', 'secondary', '', `data-client="${esc(client)}"`)}${button('allow', '允许本次连接', '', 'primary', '', `data-client="${esc(client)}"`)}</div></div>`,
    )
    .join('');
  const access = state.access
    .map(
      (s) =>
        `<div class="card"><div class="spread"><b>${esc(s.client)}</b>${button('deny', '撤销授权', '', 'padded danger', '', `data-client="${esc(s.client)}"`)}</div><p>${s.valid ? `${{ preview: '预览', read: '只读', apply: '受限直改' }[s.mode]} · ${s.ids.length} 项 · ${new Date(s.until).toLocaleTimeString()} 过期` : '选区已变化，撤销后重新配对'}</p></div>`,
    )
    .join('');
  const plans = state.proposals
    .map((p) => {
      const attr = `data-client="${esc(p.client)}" data-request="${esc(p.requestId)}"`;
      return `<div class="card"><b>${esc(p.client)} · 修订 ${p.revision}</b><small>${p.ops.length} 项操作</small>${p.preview ? candidate(p.preview) : ''}${Object.values(
        p.summary,
      )
        .map(
          (x) =>
            '<p>采样带共 ' + x.count + ' 格，其中 ' + x.normal + ' 格浅色、' + x.highlight + ' 格高亮</p>',
        )
        .join(
          '',
        )}<details><summary>查看操作明细</summary><code>${esc(JSON.stringify(p.ops, null, 2))}</code></details><div class="row">${button('reject', '拒绝', '', 'secondary', '', attr)}${button('approve', p.valid ? '应用修改' : '预览已过期', '', 'primary', '', attr + (p.valid ? '' : ' disabled'))}</div></div>`;
    })
    .join('');
  show(
    'agent',
    '外部 Agent',
    `<div class="spread"><span class="row"><i class="statusDot ${state.enabled ? 'active' : ''}"></i>本机桥接${state.enabled ? '已启用' : '已关闭'}</span>${state.enabled ? button('off', '断开全部连接', '', 'secondary danger') : button('on', '启用本机桥接', '', 'primary')}</div>
 ${pending + plans + access}<p class="note">授权绑定当前图稿与选区，30 分钟无写入后失效。外部客户端可能将读取的内容发送给模型。保存、导出和插件管理仅限本机操作。</p>
 <div class="block"><b>MCP 客户端配置</b><code>${esc(state.cli)}<br>["mcp", "--stdio"]</code><p>启用桥接后，在外部客户端调用 scidraw_context，或从同一终端运行 scidraw context --json。批准配对后重试。</p></div>`,
    button('doctor', '测试连接') + button('copy', '复制配置', 'duplicate', 'primary'),
  );
}

function plugins() {
  const requested = $('#paper-figures')?.value || '';
  const expanded = $('#paper-preview')?.open ?? (innerHeight >= 720 && !state.installed.length);
  show(
    'plugins',
    '本地插件',
    `<section class="paper-assistant">
      <div class="spread"><b>从论文制作模板</b>${button('copyPaperPrompt', '复制给 AI', 'duplicate', 'secondary', '复制完整提示词给 AI')}</div>
      <p>将提示词和论文一起发给支持读图、生成文件的 AI。下载它返回的 .scidrawpack，点击下方「从文件安装」。</p>
      <label>指定图号（选填）<input id="paper-figures" type="text" maxlength="120" value="${esc(requested)}" placeholder="例如图 2b、图 4，留空分析全文" /></label>
      <details id="paper-preview" ${expanded ? 'open' : ''}>
        <summary>查看完整提示词与打包示例</summary>
        <pre id="paper-prompt" tabindex="0"></pre>
      </details>
      <small>仅复制提示词。SciDraw 不会上传论文或当前工程。</small>
    </section>
    <div class="spread"><b>已安装的插件</b><small>${state.installed.length} 个</small></div>
    ${state.installed.map((p) => `<div class="card"><div class="spread"><b>${esc(p.name)}</b>${button('remove', '卸载', '', 'padded danger', '', `data-key="${esc(p.key)}"`)}</div><code>${esc(p.key)}</code><small>${esc(p.license)}</small></div>`).join('') || '<p>还没有本地插件。可以先安装地学示例，体验参数化组件和可编辑模板。</p>'}`,
    button('demoPack', '安装地学示例') +
      button('paperDemo', '安装论文示例') +
      button('install', '从文件安装', 'open', 'primary'),
  );
  const field = $('#paper-figures');
  const refresh = () => {
    const scope = field.value.trim();
    $('#problem').textContent = '';
    $('#paper-prompt').scrollTop = 0;
    $('#paper-prompt').textContent = (scope ? '本次只处理论文中的' + scope + '。\n\n' : '') + PaperPrompt;
  };
  field.addEventListener('input', refresh);
  refresh();
}

function checks(r) {
  validation = r;
  const b = paper(),
    bad = r.issues.some((i) => i.severity === 'error');
  const content =
    `<div class="spread"><b>画板 01 · ${b.widthMm} × ${b.heightMm} mm</b><small>修订 ${r.revision}</small></div>` +
    (r.issues.length
      ? `<div class="list">${r.issues.map((v) => `<div class="card"><b>${esc(v.message)}</b><small>${esc(v.suggestion)}</small>${find(v.objectId) ? button('locate', '定位 ' + esc(nodeTitle(find(v.objectId))), 'find', 'secondary', '', `data-id="${esc(v.objectId)}"`) : ''}</div>`).join('')}</div>`
      : '<div class="note positive">✓ 几何、端口、画板边界与基本字号检查通过</div>') +
    (r.export
      ? `<select id="format" aria-label="文件格式"><option value="pdf">PDF · 矢量文档</option><option value="svg">SVG · 矢量图形</option><option value="png">PNG · 位图</option></select><select hidden id="ppi" aria-label="图像分辨率">${[600, 300].map((z) => `<option value="${z}">${z} ppi · ${Math.round((b.widthMm * z) / 25.4)} × ${Math.round((b.heightMm * z) / 25.4)} px</option>`).join('')}</select><p>仅导出画板中的图形。PDF 保留普通文字，SVG 使用本机字体。请在投稿前核对字体和标注位置。</p>`
      : '<p>基础检查不判断研究内容。请人工复核文字重叠、样式和期刊要求。</p>');
  show(
    'check',
    r.export ? '导出图稿' : '图稿检查',
    content,
    cancel() +
      button(
        r.export ? 'write' : 'export',
        r.export ? '选择位置并导出' : '导出图稿',
        'export',
        'primary',
        '',
        bad ? 'disabled' : '',
      ),
  );
}
function renderWebFileMenu() {
  const m = (k, l, hot, i = k) => button(k, `${l}<small>${hot}</small>`, i, '', l);
  menu.innerHTML =
    m('new', '新建图稿', '⌘N') +
    m('open', '打开工程', '⌘O') +
    m('save', '保存工程', '⌘S') +
    m('saveAs', '另存为', '⇧⌘S', 'save') +
    '<hr>' +
    m('rename', '修改名称', '', 'edit') +
    m('export', '导出图稿', '⇧⌘E') +
    '<hr>' +
    m('help', '快捷键和入门', '');
  Object.assign(menu.style, { left: '12px', top: '51px' });
}
function command(k, el) {
  const ns = chosen(),
    n = ns[0],
    id = n?.id,
    prop = el?.dataset || {};
  if (k !== 'file') menu.hidden = true;
  if (
    ['save', 'saveAs', 'open', 'export', 'check', 'new'].includes(k) &&
    document.activeElement?.dataset?.field
  )
    document.activeElement.blur();
  switch (k) {
    case 'shapeGroup':
      Palette.browse(prop.group);
      break;
    case 'clearFilter':
      Palette.browse();
      break;
    case 'favorites':
    case 'recent':
      Palette.toggle(k);
      break;
    case 'libPrev':
    case 'libNext':
      Palette.step(k === 'libNext' ? 1 : -1);
      break;
    case 'favorite':
      post('favorite', { type: prop.favorite });
      break;
    case 'shapeNotices':
      show(
        'shapeNotices',
        '图形来源',
        '<p>部分矢量图形由 draw.io 32.7.4 图形库转换，版权归原作者。许可及来源见应用包 Contents/Resources/ShapeNotices.txt。</p>',
        button('close', '知道了', '', 'primary'),
      );
      break;
    case 'gridSnap':
      post('gridPrefs', { snap: !state.gridPrefs.snap });
      break;
    case 'gridSettings':
    case 'gridCorner':
      GridView.toggle(el);
      break;
    case 'snap': {
      const enabled = !state.snapEnabled;
      setSnapping(enabled);
      post('snap', { enabled });
      break;
    }
    case 'file':
      if (!desktopUI) renderWebFileMenu();
      menu.hidden = false;
      break;
    case 'left':
    case 'right': {
      if (k === 'left') heldLeft = true;
      else heldRight = true;
      const side = $('#' + k);
      side.hidden = !side.hidden;
      if (innerWidth <= 1000 && !side.hidden) $(k === 'left' ? '#right' : '#left').hidden = true;
      break;
    }
    case 'library':
    case 'layers':
      slot = k;
      frame();
      library();
      break;
    case 'props':
    case 'history':
      panel = k;
      frame();
      inspector();
      break;
    case 'find':
      slot = 'library';
      $('#left').hidden = false;
      frame();
      library();
      Palette.browse();
      $('#query').focus();
      break;
    case 'new':
      show(
        'new',
        '新建图稿',
        `<label>工程名称<input id="newTitle" maxlength="100" value="未命名图稿"></label><div class="twocol"><label>宽度 · mm<input type="number" step=".1" id="newWidth" value="156"></label><label>高度 · mm<input type="number" step=".1" id="newHeight" value="96"></label></div><div class="row">${[85, 156, 170].map((w) => button('preset', w + ' mm', '', 'secondary', '', `data-width="${w}"`)).join('')}</div>`,
        button('sample', '打开采样示例') + button('create', '新建空白画板', 'new', 'primary'),
      );
      break;
    case 'preset':
      $('#newWidth').value = prop.width;
      break;
    case 'create':
    case 'sample':
      post(
        'new',
        k === 'sample'
          ? { demo: true }
          : {
              title: $('#newTitle').value.trim(),
              width: $('#newWidth').valueAsNumber,
              height: $('#newHeight').valueAsNumber,
            },
      );
      break;
    case 'rename':
    case 'renameNode':
      show(
        k,
        '修改名称',
        `<input id="name" maxlength="100" value="${esc(k === 'rename' ? current().title : n.name)}">`,
        cancel() + button('name', '确定', '', 'primary'),
      );
      $('#name').select();
      break;
    case 'name': {
      const v = $('#name').value.trim();
      if (!v) return tip('请输入名称', true);
      edit(
        [dialogType === 'rename' ? { op: 'document.rename', title: v } : { op: 'node.rename', id, name: v }],
        '修改名称',
      );
      dlg.close();
      break;
    }
    case 'help':
      show(
        'help',
        '绘图入门',
        `<p>点击组件插入，或拖到指定位置。双击画布对象编辑属性。采样带修改总数或高亮数后，括线和标注会跟随更新。</p><p>工具栏的“智能对齐”或 ⌘; 可切换吸附。靠近图形边缘、中心或等距位置时出现辅助线和间距。“网格对齐”按选区左上角吸附，点旁边的网格按钮可设置间距或隐藏标尺、网格。两者同时开启时，每个方向优先采用智能对齐。拖动中按住 Option 可暂时自由移动。</p><p>按 L，依次点击输出、输入端口建立连线。拖动已有线段添加折点，选中连线可恢复自动布线。按空格拖动画布。</p>
 <div class="note">V 选择　H 平移　R 矩形　T 文字　F 公式<br>⌘K 搜索　⌘D 复制　⌘Z 撤销　⇧⌘Z 重做<br>方向键移动 0.1 mm　按住 Shift 移动 1 mm<br>⌘0 适合窗口　⌘S 保存　⇧⌘E 导出</div><p>示例使用合成内容。科研组件中的叠片和公式用于绘图示意。</p>`,
      );
      break;
    case 'save':
    case 'saveAs':
    case 'open':
      post(k);
      break;
    case 'copyPaperPrompt':
      post('copyPaperPrompt', { text: $('#paper-prompt').textContent });
      break;
    case 'copy':
    case 'doctor':
      post(k);
      break;
    case 'redo':
    case 'undo':
      if (document.activeElement instanceof HTMLInputElement) {
        document.execCommand(k);
        return;
      }
      if (state[k]) post(k);
      break;
    case 'check':
    case 'export':
      post('check', { export: k === 'export' });
      break;
    case 'write':
      post('export', { format: $('#format').value, ppi: +$('#ppi').value, revision: validation.revision });
      break;
    case 'locate':
      dlg.close();
      select([prop.id]);
      fit();
      break;
    case 'plugins':
      plugins();
      break;
    case 'remove':
      post('remove', { key: prop.key });
      break;
    case 'install':
    case 'demoPack':
    case 'paperDemo':
      post('install', { demo: k !== 'install', paper: k === 'paperDemo' });
      break;
    case 'agent':
      agents();
      break;
    case 'on':
    case 'off':
      post('bridge', { enabled: k === 'on' });
      break;
    case 'allow':
    case 'deny':
      post(k, { client: prop.client, mode: el.closest('.card').querySelector('select')?.value || 'read' });
      break;
    case 'approve':
    case 'reject':
      post('decide', { client: prop.client, requestId: prop.request, accept: k === 'approve' });
      break;
    case 'close':
      dlg.close();
      break;
    case 'pointer':
    case 'connect':
    case 'hand':
      setTool(k);
      break;
    case 'text':
    case 'shape':
    case 'strip':
    case 'math':
      insert('core.' + k);
      break;
    case 'lockParams':
    case 'lockStyle': {
      const a = k === 'lockStyle' ? 'style' : 'params';
      edit([{ op: 'lock.patch', id, patch: { [a]: !n.locks[a] } }], '修改对象锁');
      break;
    }
    case 'delete':
      if (n)
        edit(
          ns
            .filter((v) => v.from)
            .concat(ns.filter((v) => !v.from))
            .map((v) => ({ op: 'object.delete', id: v.id })),
          '删除对象',
        );
      break;
    case 'duplicate': {
      const nodes = ns.filter((n) => !n.from);
      if (!nodes.length) return;
      const names = new Map(nodes.map((n, i) => [n.id, '$copy' + i]));
      const ops = nodes.map((n) => ({
        op: 'node.create',
        type: n.type,
        atMm: [n.frameMm.x + 3, n.frameMm.y + 3],
        params: n.params,
        bind: names.get(n.id),
      }));
      for (const n of nodes) {
        const ref = names.get(n.id);
        if (!n.snapshot) ops.push({ op: 'node.resize', id: ref, patch: { w: n.frameMm.w, h: n.frameMm.h } });
        if (Object.keys(n.overrides).length) ops.push({ op: 'style.patch', id: ref, patch: n.overrides });
        ops.push({ op: 'node.rename', id: ref, name: n.name }, { op: 'lock.patch', id: ref, patch: n.locks });
      }
      for (const e of current().edges)
        if (names.has(e.from[0]) && names.has(e.to[0]))
          ops.push({
            op: 'edge.connect',
            from: [names.get(e.from[0]), e.from[1]],
            to: [names.get(e.to[0]), e.to[1]],
          });
      edit(ops, '复制对象');
      break;
    }
    case 'alignX':
    case 'alignY': {
      const nodes = ns.filter((n) => !n.from);
      if (nodes.length < 2) return;
      const a = nodes[0].frameMm;
      edit(
        nodes.slice(1).map((n) => ({
          op: 'node.move',
          id: n.id,
          atMm: k === 'alignX' ? [a.x, n.frameMm.y] : [n.frameMm.x, a.y],
        })),
        '对齐对象',
      );
      break;
    }
    case 'route':
      edit([{ op: 'edge.setWaypoints', id, points: [] }], '恢复自动布线');
      break;
    case 'bend': {
      const pts = G.route(current(), n),
        a = pts.at(-2),
        z = pts.at(-1);
      edit(
        [
          {
            op: 'edge.setWaypoints',
            id,
            points: n.points.concat([[(a[0] + z[0]) / 2, (a[1] + z[1]) / 2 + 4]]),
          },
        ],
        '添加折点',
      );
      break;
    }
    case 'fit':
      fit();
      break;
    case 'plus':
      zoom(unit * 1.16);
      break;
    case 'minus':
      zoom(unit / 1.16);
      break;
    case 'actual':
      zoom(96 / 25.4);
      break;
  }
}
document.addEventListener('click', (e) => {
  const el = e.target.closest('[data-action],[data-tile],[data-select],[data-color]');
  if (!el) return;
  const v = el.dataset;
  if (v.tile) {
    if (e.detail > 1) return;
    panel = 'props';
    insert(v.tile);
    return;
  }
  if (v.select) {
    select(e.shiftKey ? [...new Set([...state.selected, v.select])] : [v.select]);
    return;
  }
  if (v.color) {
    edit([{ op: 'style.patch', id: state.selected[0], patch: { [v.key]: v.color } }], '更改配色');
    return;
  }
  command(v.action, el);
});
document.addEventListener('keydown', (e) => {
  if (e.isComposing || e.keyCode === 229) return;
  const t = e.target;
  if (e.key === 'Escape') {
    if (!$('#grid-popover').hidden) {
      GridView.close();
      desk.focus();
      return;
    }
    if (dlg.open) {
      dlg.close();
      return;
    }
    if (t.id === 'query' && t.value) {
      e.preventDefault();
      t.value = '';
      t.dispatchEvent(new Event('input', { bubbles: true }));
      return;
    }
    if (t instanceof HTMLInputElement) {
      inspector();
      desk.focus();
      draw();
      return;
    }
    menu.hidden = true;
    drop(true);
    setTool('pointer');
    return;
  }
  if (dlg.open) {
    if (e.key === 'Enter' && t.tagName === 'INPUT') dlg.querySelector('button.primary')?.click();
    return;
  }
  if (t instanceof HTMLSelectElement) return;
  if (t instanceof HTMLInputElement) {
    if (e.key === 'Enter') t.blur();
    return;
  }
  if (e.metaKey || e.altKey || e.ctrlKey || !state) return;
  if (e.key === ' ' && t.tagName !== 'BUTTON') {
    e.preventDefault();
    space = true;
    desk.classList.add('hand');
    return;
  }
  if (e.key === 'Enter' && chosen().length === 1 && t.tagName !== 'BUTTON') {
    focusInspector();
    return;
  }
  const action = {
    v: 'pointer',
    h: 'hand',
    r: 'shape',
    f: 'math',
    t: 'text',
    l: 'connect',
    Backspace: 'delete',
    Delete: 'delete',
  }[e.key];
  if (action) {
    e.preventDefault();
    command(action);
    return;
  }
  if (e.key.startsWith('Arrow')) {
    e.preventDefault();
    const m = e.shiftKey ? 1 : 0.1;
    const ops = movement(
      G.clone(current()),
      state.selected,
      e.key === 'ArrowLeft' ? -m : e.key === 'ArrowRight' ? m : 0,
      e.key === 'ArrowUp' ? -m : e.key === 'ArrowDown' ? m : 0,
    );
    if (ops.length) edit(ops, '微调位置');
  }
});
document.addEventListener('keyup', (e) => {
  if (e.key === ' ') {
    space = false;
    desk.classList.toggle('hand', tool === 'hand');
  }
});
dlg.addEventListener('close', () => (dialogType = ''));
function setShapePrefs(data) {
  if (!state) return;
  state.shapePrefs = data;
  Palette.render();
}
function receiveWebKit(type, data) {
  if (type === 'shapePrefs') return setShapePrefs(data);
  if (type === 'gridSetting') {
    if (state) setGridPrefs(data);
    return;
  }
  if (type === 'snapSetting') {
    if (state) setSnapping(data);
    return;
  }
  if (type === 'toast' || type === 'error') {
    tip(data, type === 'error');
    return;
  }
  if (type === 'exported') {
    dlg.close();
    tip('已导出 ' + data);
    return;
  }
  if (type === 'command') {
    command(data);
    return;
  }
  if (type === 'checks') {
    checks(data);
    return;
  }
  applySnapshot(type, data);
}
function applySnapshot(type, data) {
  const reset = type === 'reset' || !state,
    old = state;
  state = window.snapshot = data;
  if (type === 'tick' && old) {
    frame({ statusOnly: true });
    if (
      dlg.open &&
      dialogType === 'agent' &&
      (old.access.length !== state.access.length || old.proposals.length !== state.proposals.length)
    )
      agents();
    return;
  }
  if (reset) {
    endTile();
    dlg.close();
    menu.hidden = true;
    tool = 'pointer';
    from = null;
    drag = null;
    panel = 'props';
    smallScreen();
    setTool('pointer');
  }
  if (type === 'installed') {
    dlg.close();
    slot = 'library';
    Palette.browse();
    $('#left').hidden = false;
  }
  if (old && !reset && old.selected.join() !== state.selected.join()) $('#right section').scrollTop = 0;
  if (
    old &&
    !reset &&
    old.doc.revision !== current().revision &&
    old.doc.documentId === current().documentId &&
    old.doc.nodes.length < current().nodes.length &&
    innerWidth <= 1000
  )
    $('#left').hidden = true;
  frame();
  library();
  inspector();
  if (
    reset ||
    (autofit &&
      (old.doc.boards[0].widthMm !== paper().widthMm || old.doc.boards[0].heightMm !== paper().heightMm))
  )
    fit();
  else if (!drag || !drag.moved) {
    position();
    draw();
  }
  if (type === 'pair' && !dlg.open) agents();
  else if (dlg.open && dialogType === 'agent') agents();
  else if (dlg.open && dialogType === 'plugins') plugins();
}

if (desktopUI) {
  // The desktop waits for Tauri's event subscription before sending ready.
  window.scidrawCanvas = { command, checks, tip, setGridPrefs, setSnapping, setShapePrefs, applySnapshot };
} else {
  window.post = post;
  window.receive = receiveWebKit;
  post('ready');
}
