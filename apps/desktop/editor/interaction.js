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
// This file only connects UI events and DOM state to the shared Rust kernel.
const desktopUI = window.scidrawUI;
const post = (action, fields = {}) =>
  window.post(
    action,
    ['edit', 'select', 'page', 'check'].includes(action) && state?.activePage
      ? { ...fields, pageId: state.activePage }
      : fields,
  );
const G = { ink: graphics('ink'), blue: graphics('blue') };
const ShapeLibrary = (() => {
  // Each static entry needs only a run index. Resolve labels and artwork
  // on demand. Only dynamic plugins require complete JS catalog objects.
  const runs = graphics('ShapeLibrary.groups');
  const items = new Uint32Array(runs.reduce((total, run) => total + run[2], 0));
  let offset = 0;
  runs.forEach(([, , length], i) => {
    items.fill(i, offset, offset + length);
    offset += length;
  });
  const category = (id) => runs[items[id]][0];
  const sourceOf = (c) => (typeof c === 'number' ? runs[items[c]][1] : c.source);
  function cards(entries) {
    const ids = entries.filter((c) => typeof c === 'number');
    if (!ids.length) return entries;
    const page = graphics('ShapeLibrary.cards', ids);
    let next = 0;
    return entries.map((c) => (typeof c === 'number' ? page[next++] : c));
  }
  function get(type) {
    if (type?.startsWith('core.lib-') || type === 'core.vector') return graphics('ShapeLibrary.get', type);
  }
  return { items, cards, get, category, sourceOf };
})();
const edit = (ops, label) => post('edit', { revision: current().revision, ops, label });
const select = (ids) => post('select', { ids: window.SciArrange.expand(current(), ids) });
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
  desktopUI.project(state, { tool, slot, panel }, graphics('view.percent', unit), iconPaths);
  if (!statusOnly) GridView.controls(state.gridPrefs);
}
function thumb(c) {
  return graphics('art.thumb', c);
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
  function filterItems(pool, tokens) {
    if (!tokens.length) return source ? pool.filter((c) => ShapeLibrary.sourceOf(c) === source) : pool;
    const scores = special[group] ? null : graphics('ShapeLibrary.ranks', tokens);
    const phrase = tokens.join('');
    const buckets = [[], [], []];
    for (const c of pool) {
      if (source && ShapeLibrary.sourceOf(c) !== source) continue;
      let score;
      if (typeof c === 'number') score = scores[c];
      else {
        if (!normalized.has(c.type))
          normalized.set(c.type, fold([c.label, c.type, c.source, c.group, ...c.tags].join(' ')));
        const words = normalized.get(c.type);
        if (!tokens.every((t) => words.includes(t))) continue;
        const label = fold(c.label);
        score = label === phrase ? 0 : label.startsWith(phrase) ? 1 : 2;
      }
      if (score < 3) buckets[score].push(c);
    }
    return buckets.flat();
  }
  function index() {
    // The static library lives locally, independently of document updates and installed packs.
    const key = JSON.stringify(state.catalog.map((c) => [c.type, c.digest]));
    if (signature === key) return;
    signature = key;
    groups = new Map();
    all = [...state.catalog];
    for (let i = 0; i < ShapeLibrary.items.length; ++i) all.push(i);
    normalized.clear();
    for (const c of all) {
      const category =
        typeof c === 'number'
          ? ShapeLibrary.category(c)
          : c.group || c.source || (c.tags.includes('基础') ? '基础图元' : '科研组件');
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
  let hoverGeneration = 0;
  function dismiss() {
    ++hoverGeneration;
    clearTimeout(previewTimer);
    preview.hidden = true;
    preview.replaceChildren();
  }
  function display(e) {
    const target = e.target.closest('[data-tile]');
    if (!target || target.contains(e.relatedTarget)) return;
    dismiss();
    const generation = hoverGeneration;
    previewTimer = setTimeout(async () => {
      if (!target.isConnected || hoverTile || drag || dlg.open) return;
      const c = lib(target.dataset.tile);
      if (!c) return;
      const r = target.getBoundingClientRect();
      let content = target.querySelector('svg')?.outerHTML;
      if (!content) {
        try {
          content = c.type.startsWith('core.lib-') ? (await window.scidrawThumbnails([c.type]))[0] : thumb(c);
        } catch (error) {
          if (generation === hoverGeneration) tip(String(error), true);
          return;
        }
      }
      if (generation !== hoverGeneration || !target.isConnected || hoverTile || drag || dlg.open) return;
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
  const visible = new WeakSet();
  const pending = new Set();
  let fetching = false;
  async function loadThumbnails() {
    if (fetching) return;
    fetching = true;
    try {
      while (pending.size) {
        const batch = Array.from(pending).slice(0, 48);
        for (const el of batch) pending.delete(el);
        const icons = await window.scidrawThumbnails(batch.map((el) => el.dataset.tile));
        batch.forEach((el, i) => {
          if (visible.has(el) && el.isConnected && !el.querySelector('svg'))
            el.insertAdjacentHTML('afterbegin', icons[i]);
        });
      }
    } catch (error) {
      tip(String(error), true);
    } finally {
      fetching = false;
      if (pending.size) void loadThumbnails();
    }
  }
  const observer = new IntersectionObserver(
    (entries) => {
      for (const { target: el, isIntersecting } of entries) {
        if (!el.isConnected) continue;
        if (isIntersecting) {
          visible.add(el);
          if (!el.querySelector('svg')) pending.add(el);
        } else {
          visible.delete(el);
          pending.delete(el);
          el.querySelector('svg')?.remove();
        }
      }
      void loadThumbnails();
    },
    { rootMargin: '100px' },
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
    return `<div class="group${named ? ' named' : ''}">${ShapeLibrary.cards(items)
      .map((c) => card(c, named))
      .join('')}</div>`;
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
      const name = ShapeLibrary.sourceOf(item);
      if (name) sources.set(name, (sources.get(name) || 0) + 1);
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
    pending.clear();
    const scroll = resetScroll ? 0 : results.scrollTop;
    if ($('#query').value !== search) $('#query').value = search;
    filters();
    const tokens = search.trim().split(/\s+/).map(fold).filter(Boolean);
    if (!tokens.length) normalized.clear();
    pager.hidden = true;
    if (!group && !tokens.length) results.innerHTML = overview();
    else {
      const pool = special[group]
        ? state.shapePrefs[group].map(lib).filter(Boolean)
        : groups.get(group) || all;
      const found = filterItems(pool, tokens);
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
    pending.clear();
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
    el.innerHTML = `<h3>${esc(pageLabel())}</h3><div class="layers">${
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
      button('versions', '历史版本', 'recent') +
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
    html = `<div class="block"><div class="spread"><h3 class="ellipsis">${esc(pageLabel())}</h3>${ib('pages', '管理画板', 'pages')}</div>${row('宽度 · mm', field('widthMm', b.widthMm, '画板宽度', 'step=".1"'))}${row('高度 · mm', field('heightMm', b.heightMm, '画板高度', 'step=".1"'))}</div>
 <div class="block"><h3>图稿</h3><p>${current().nodes.length} 个对象 · ${current().edges.length} 条连线</p>${button('rename', '修改工程名称', 'edit')}${button('check', '检查图稿', 'check')}</div>
 <div><p>点选画板中的图形以修改属性。按住 Shift 点选多个对象。</p></div>`;
  } else if (ns.length > 1) {
    html = `<div class="block"><h3>已选 ${ns.length} 个对象</h3><div id="arrange-panel"></div>${button('duplicate', '复制对象', 'duplicate')}${button('delete', '删除选中项', 'trash', 'secondary danger')}</div>`;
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
        const preview = graphics('art.strip', n);
        fields = `${row('总格数', field('count', count, '总格数', disabled))}${row('末端高亮数', field('highlight', highlight, '末端高亮数', disabled))}${row('普通格数', `<span class="derived" id="normal">${preview.normal}</span>`)}
 <div class="stripmini">${stripMarkup(preview.colors)}</div><small class="summary">普通格数由总格数减去高亮数得到</small>`;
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
      if (n.type === 'core.math') {
        if (p.tex) fields = `<p class="tex-label">${esc(p.text)}</p>`;
        fields += button('editEquation', '编辑 LaTeX 公式', 'math', 'secondary', '', disabled);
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
        key = isText ? 'ink' : n.type === 'core.vector' && !p.stroke ? 'fill' : 'accent',
        base = s[key] || (isText ? G.ink : G.blue);
      const colors = [G.blue, '#267F76', '#BE673E', '#7654AD', '#AA476B', G.ink, '#15191F'];
      if (!missing && def?.kind !== 'illustration')
        html += `<div class="block"><div class="spread"><h3>外观</h3>${button('lockStyle', '', n.locks.style ? 'lock' : 'unlock', 'small' + (n.locks.style ? ' on' : ''), '锁定或解锁外观')}</div><h4>${isText ? '文字颜色' : key === 'fill' ? '填充色' : '强调色'}</h4><div class="colors">${colors.map((c) => `<button title="${c}" data-color="${c}" data-key="${key}" class="${c === base ? 'active' : ''}" style="background:${c}" ${styleOff}></button>`).join('')}</div>${isText || 'title' in p || n.type === 'core.strip' ? row('字号 · pt', field('size', s.size || 8, '字号', 'step=".5" ' + styleOff)) : ''}</div>`;
    }
    html += `<div class="actionicons">${n.from ? '' : button('duplicate', '复制', 'duplicate', 'padded')}${button('delete', '删除', 'trash', 'padded danger')}</div>`;
  }
  if (ns.length)
    html += `<div class="block sci-actions">
      <div class="sci-style-pair">${button('brush', '格式刷', 'brush', 'secondary', '选择格式来源后按 B，点击目标应用')}${button('appearance', '设置外观', 'edit')}</div>
      ${ns.length > 1 ? button('boolean', '图形布尔运算', 'boolean') + button('panels', '多图组合', 'grid') : ''}${button('palette', '科研配色', 'palette')}${window.SciPackStudio.launchButton()}</div>`;
  else
    html += `<div class="block sci-actions">${button('journal', '期刊尺寸', 'pages')}${button('workshop', '科研工具', 'workshop')}</div>`;
  el.innerHTML = html;
  if (el.querySelector('#arrange-panel')) window.SciArrange.render();
}

function draw(doc = current()) {
  paint(graphics('art.draw', doc, state.selected, unit, tool === 'connect', from));
}

let dragLayer = null;
let paintedSelection = [];

function finishPreview() {
  if (!dragLayer) return;
  dragLayer = null;
  graphics('gesture.finish');
}

function paint({ markup, bounds, width, height }) {
  finishPreview();
  paintedSelection = state.selected;
  const viewBox = [0, 0, width, height].join(' ');
  if (canvas.getAttribute('viewBox') !== viewBox) {
    canvas.setAttribute('viewBox', viewBox);
    $('#caption').innerHTML = '<span class="ellipsis"></span><span>' + width + ' × ' + height + ' mm</span>';
  }
  $('#caption').firstElementChild.textContent = pageLabel();
  canvas.setAttribute('aria-label', pageLabel());
  canvas.innerHTML = markup;
  GridView.highlight(bounds, unit);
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
  if (axes?.length) canvas.insertAdjacentHTML('beforeend', graphics('overlay.grid', axes, unit, x, y));
}
function clearGuides() {
  $('#grid-marker')?.remove();
  $('[data-action="gridSnap"]')?.classList.remove('bypassed');
  $('#snap-guides')?.remove();
  $('#placement')?.remove();
  $('[data-action="snap"]')?.classList.remove('bypassed');
}

function showGuides(guides, bypass) {
  $('#snap-guides')?.remove();
  $('[data-action="snap"]').classList.toggle('bypassed', state.snapEnabled && bypass);
  if (guides.length)
    canvas.insertAdjacentHTML('beforeend', graphics('overlay.guides', guides, unit, paper()));
}
function tilePosition(type, xy, bypass) {
  const c = lib(type);
  if (!c) return;
  return graphics(
    'gesture.tile',
    RulerGuides.snapDoc(),
    c,
    c.kind === 'template' ? state.catalog : [],
    xy,
    unit,
    state.snapEnabled && !bypass,
    gridStep(bypass),
  );
}
let placementPointer = null;
function previewTile() {
  clearGuides();
  const { xy, option } = placementPointer;
  const result = tilePosition(hoverTile, xy, option);
  if (!result) return;
  const { x, y, guides } = result;
  canvas.insertAdjacentHTML('beforeend', graphics('overlay.placement', result, unit));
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
  const p = graphics('view.position', paper(), unit, desk.clientWidth, desk.clientHeight, inset(), pan);
  for (const [key, value] of Object.entries(p)) board.style[key] = value + 'px';
  GridView.render(state.gridPrefs, paper(), unit);
  RulerGuides.render();
  desktopUI.zoom(graphics('view.percent', unit));
}
function fit() {
  if (!state) return;
  unit = graphics('view.fit', paper(), desk.clientWidth, desk.clientHeight, inset());
  pan = [0, 0];
  autofit = true;
  position();
  draw();
}
function zoom(z, x, y) {
  const r = desk.getBoundingClientRect();
  [unit, pan] = graphics('view.zoom', unit, z, pan, x, y, inset(), r.left, r.top, r.width, r.height);
  autofit = false;
  position();
  draw();
}
function pointer(e) {
  const r = board.getBoundingClientRect();
  return graphics('view.pointer', e.clientX, e.clientY, r.left, r.top, unit);
}
function setTool(k, redraw = true) {
  if (k !== 'brush') window.SciStudio?.stop();
  tool = k;
  from = null;
  desk.classList.toggle('brush-tool', k === 'brush');
  desk.classList.toggle('hand', k === 'hand' || space);
  desk.classList.toggle('connect', k === 'connect');
  $('#hint').hidden = k !== 'connect';
  $('#hint').textContent = '点选蓝色输出端口，再选择输入端口 · Esc 退出';
  if (!redraw) return;
  frame();
  draw();
}
function insert(type, xy, bypass = false) {
  const c = lib(type);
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
    const atMm =
      c.definition?.format === 'scidraw.fragment' ? graphics('gesture.insert', current(), c) : [0, 0];
    edit([{ op: 'template.insert', type, atMm }], '插入模板');
    return;
  }
  const atMm = graphics('gesture.insert', current(), c);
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
    const points = structuredClone(n.points);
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
function stripMarkup(colors) {
  return colors.map((color) => `<i style="background:${esc(color)}"></i>`).join('');
}
document.addEventListener('input', (e) => {
  const t = e.target;
  if (['highlight', 'count'].includes(t.dataset.field)) {
    const count = $('[data-field="count"]').valueAsNumber,
      highlight = $('[data-field="highlight"]').valueAsNumber;
    const doc = structuredClone(current()),
      n = doc.nodes.find((n) => n.id === state.selected[0]);
    const preview = graphics('art.strip', n, lib(n.type), { count, highlight });
    $('#normal').textContent = preview?.normal ?? '—';
    if (preview) {
      $('.stripmini').innerHTML = stripMarkup(preview.colors);
      Object.assign(n, preview.node);
      draw(doc);
    }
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
  if (tool === 'brush' && !space) {
    e.preventDefault();
    window.SciStudio.paint(key, e.shiftKey);
    return;
  }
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
  const ids = window.SciArrange.expand(current(), state.selected.includes(key) ? state.selected : [key]);
  if (e.shiftKey) {
    select(window.SciArrange.toggle(current(), state.selected, key));
    return;
  }
  if (!state.selected.includes(key) || ids.length !== state.selected.length) select(ids);
  panel = 'props';
  if (n.locked || n.locks?.position) return;
  if (current().groups?.length) {
    const grouped = new Set(current().groups.flatMap((g) => g.members));
    const selected = new Set(ids);
    if (current().nodes.some((o) => selected.has(o.id) && grouped.has(o.id) && o.locks?.position))
      return tip('编组中有固定对象，请先解锁', true);
  }
  drag = {
    ...base,
    mode: n.from ? 'edge' : obj.dataset.resize && ids.length === 1 ? 'resize' : 'move',
    key,
    ids,
    point: obj.dataset.point,
    corner: obj.dataset.resize,
  };
  post('busy', { id: key });
});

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
  const { ux, uy, dx, dy, started } = graphics('view.drag', e.clientX, e.clientY, t.px[0], t.px[1], unit);
  if (!t.moved && !started) return;
  t.moved = true;
  if (t.mode === 'pan') {
    pan = graphics('view.pan', t.pan, ux, uy);
    autofit = false;
    position();
    return;
  }
  const end = pointer(e);
  if (t.mode === 'box') {
    const box = graphics('gesture.marquee', current(), t.start, end, dx, dy);
    $('#marquee')?.remove();
    canvas.insertAdjacentHTML('beforeend', graphics('overlay.box', box, unit));
    t.box = box.ids;
    return;
  }
  t.raw = { dx, dy, end };
  t.option = e.altKey;
  previewDrag(t);
});

// Look up the stable SVG groups once per gesture. Moving a complex stencil only
// changes its transform. Resizing or rerouting replaces that object's children.
function paintDrag({ moved, resized, edges, handles, bounds }) {
  const { nodes, links, grips } = dragLayer;
  for (const [id, x, y] of moved) {
    const el = nodes.get(id);
    if (x === 0 && y === 0) el.removeAttribute('transform');
    else {
      const shift = `translate(${x} ${y})`;
      if (el.getAttribute('transform') !== shift) el.setAttribute('transform', shift);
    }
  }
  for (const [id, markup] of resized) nodes.get(id).innerHTML = markup;
  for (const [id, markup] of edges) links.get(id).innerHTML = markup;
  if (handles !== dragLayer.handles) {
    grips.innerHTML = handles;
    dragLayer.handles = handles;
  }
  GridView.highlight(bounds, unit);
}

function previewDrag(t) {
  const { mode, key, ids, point, corner, raw } = t;
  if (t.revision !== current().revision) {
    t.ops = [];
    clearGuides();
    draw();
    return;
  }
  const first = dragLayer?.gesture !== t;
  if (first) {
    const nodes = new Map();
    const links = new Map();
    const root = canvas.firstElementChild;
    for (const el of root.children) {
      if (el.dataset.id) nodes.set(el.dataset.id, el);
      if (el.dataset.connector) links.set(el.dataset.connector, el);
    }
    dragLayer = { gesture: t, nodes, links, grips: root.lastElementChild };
  }
  const preview = graphics(
    'gesture.patch',
    first ? RulerGuides.snapDoc() : null,
    { mode, key, ids, point, corner, raw },
    unit,
    state.snapEnabled && !t.option,
    gridStep(t.option),
    state.selected,
    tool === 'connect',
    from,
    first ? paintedSelection : null,
  );
  if (!preview) return;
  t.ops = preview.ops;
  clearGuides();
  if (!preview.artwork) return;
  paintDrag(preview.artwork);
  if (mode === 'move') showGuides(preview.guides, t.option);
  markGrid(preview.gridAxes, preview.point?.[0], preview.point?.[1], t.option);
}

function drop(cancel = false) {
  if (!drag) return;
  const t = drag;
  drag = null;
  finishPreview();
  clearGuides();
  desk.classList.remove('dragging');
  $('#marquee')?.remove();
  if (t.mode === 'box' && !cancel) select([...new Set([...(t.add ? state.selected : []), ...(t.box || [])])]);
  if (['edge', 'move', 'resize'].includes(t.mode)) {
    if (!cancel && t.ops?.length)
      post('edit', {
        revision: t.revision,
        ops: t.mode === 'move' ? window.SciArrange.move(current(), t.ids, t.ops) : t.ops,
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
    if (e.ctrlKey || e.metaKey) zoom(graphics('view.wheel', unit, e.deltaY), e.clientX, e.clientY);
    else {
      pan = graphics('view.pan', pan, -e.deltaX, -e.deltaY);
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
  zoom(graphics('view.pinch', startUnit, e.scale), e.clientX, e.clientY);
});
desk.addEventListener('dblclick', (e) => {
  const k = e.target.closest('[data-id]')?.dataset.id;
  if (k && window.SciArrange.isGrouped(current(), k)) {
    focusMember = k;
    post('select', { ids: [k] });
  } else if (k && find(k)?.type === 'core.math') window.SciEquations.open(find(k));
  else if (k) focusInspector();
});
let focusMember = null;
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
  return graphics('art.candidate', doc);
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
    window.SciPackStudio.launchButton() +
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
    `<div class="spread"><b>${esc(pageLabel())} · ${b.widthMm} × ${b.heightMm} mm</b><small>修订 ${r.revision}</small></div>` +
    (r.issues.length
      ? `<div class="list">${r.issues.map((v) => `<div class="card"><b>${esc(v.message)}</b><small>${esc(v.suggestion)}</small>${find(v.objectId) ? button('locate', '定位 ' + esc(nodeTitle(find(v.objectId))), 'find', 'secondary', '', `data-id="${esc(v.objectId)}"`) : ''}</div>`).join('')}</div>`
      : '<div class="note positive">✓ 几何、端口、画板边界与基本字号检查通过</div>') +
    (r.export
      ? `<select id="format" aria-label="文件格式"><option value="pdf">PDF · 矢量文档</option><option value="svg">SVG · 矢量图形</option><option value="png">PNG · 位图</option></select><select hidden id="ppi" aria-label="图像分辨率">${[600, 300].map((z) => `<option value="${z}">${z} ppi · ${Math.round((b.widthMm * z) / 25.4)} × ${Math.round((b.heightMm * z) / 25.4)} px</option>`).join('')}</select><p>仅导出画板中的图形。PDF 保留普通文字，SVG 使用本机字体。请在投稿前核对字体和标注位置。</p>`
      : '<p>基础检查不判断研究内容。请人工复核文字重叠、样式和期刊要求。</p>');
  show(
    'check',
    r.export ? '导出图稿' : '图稿检查',
    content + button('preflight', '按刊印尺寸检查', 'workshop'),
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

function command(k, el) {
  const ns = chosen(),
    n = ns[0],
    id = n?.id,
    prop = el?.dataset || {};
  if (k !== 'file') menu.hidden = true;
  if (tool === 'brush' && k !== 'brush' && k !== 'close') setTool('pointer');
  if (window.SciStudio?.run(k)) return;
  if (k === 'pages' || k.startsWith('page')) return Sheets.run(k, el);
  if (k.startsWith('guide')) return RulerGuides.run(k);
  if (k === 'arrange') return window.SciArrange.open();
  if (k === 'autoLayout') return window.SciArrange.run('auto');
  if (
    ['group', 'ungroup'].includes(k) ||
    (['duplicate', 'delete'].includes(k) &&
      ns.length > 1 &&
      ns.some((o) => window.SciArrange.isGrouped(current(), o.id)))
  )
    return window.SciArrange.run(k);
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
        `<label>工程名称<input id="newTitle" maxlength="100" value="未命名图稿"></label><div class="twocol"><label>宽度 · mm<input type="number" step=".1" id="newWidth" value="156"></label><label>高度 · mm<input type="number" step=".1" id="newHeight" value="96"></label></div><div class="row">${[85, 156, 170].map((w) => button('preset', { 85: '单栏 ', 156: '中文稿 ', 170: '双栏 ' }[w] + w + ' mm', '', 'secondary', '', `data-width="${w}"`)).join('')}</div>`,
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
        `<p>点击组件插入，或拖到指定位置。双击画布对象编辑属性。采样带修改总数或高亮数后，括线和标注会跟随更新。</p><p>工具栏的“智能对齐”或 ⌘; 可切换吸附。靠近图形边缘、中心或等距位置时出现辅助线和间距。“网格对齐”按选区左上角吸附，点旁边的网格按钮可设置间距或隐藏标尺、网格。两者同时开启时，每个方向优先采用智能对齐。拖动中按住 Option 可暂时自由移动。</p><p>从标尺拖出参考线，双击修改位置，拖出画板删除。Shift 多选后点“排列”或按 ⌘G 编组，⇧⌘G 取消编组。双击组内对象可编辑单个成员。底部可添加画板，保存包含全部画板，导出仅包含当前画板。</p><p>按 L，依次点击输出、输入端口建立连线。拖动已有线段添加折点，选中连线可恢复自动布线。按空格拖动画布。</p>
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
      post('export', {
        format: $('#format').value,
        ppi: +$('#ppi').value,
        revision: validation.revision,
        pageId: validation.pageId,
      });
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
      const ops = graphics('gesture.duplicate', ns, current().edges);
      if (ops.length) edit(ops, '复制对象');
      break;
    }
    case 'alignX':
    case 'alignY': {
      const ops = graphics('gesture.align', ns, k);
      if (ops.length) edit(ops, '对齐对象');
      break;
    }
    case 'route':
      edit([{ op: 'edge.setWaypoints', id, points: [] }], '恢复自动布线');
      break;
    case 'bend':
      edit(graphics('gesture.bend', current(), n), '添加折点');
      break;
    case 'fit':
      fit();
      break;
    case 'plus':
    case 'minus':
    case 'actual':
      zoom(k);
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
    if (e.shiftKey) select(window.SciArrange.toggle(current(), state.selected, v.select));
    else post('select', { ids: [v.select] });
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
  if (state && e.ctrlKey && !e.metaKey && e.key.toLowerCase() === 'g') {
    e.preventDefault();
    command(e.shiftKey ? 'ungroup' : 'group');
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
    b: 'brush',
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
    const ops = graphics('gesture.nudge', current(), state.selected, e.key, e.shiftKey);
    if (ops.length) edit(window.SciArrange.move(current(), state.selected, ops), '微调位置');
  }
});
document.addEventListener('keyup', (e) => {
  if (e.key === ' ') {
    space = false;
    desk.classList.toggle('hand', tool === 'hand');
  }
});
dlg.addEventListener('close', () => {
  if (dlg.open) return;
  dialogType = '';
  dlg.replaceChildren();
});
function setShapePrefs(data) {
  if (!state) return;
  state.shapePrefs = data;
  Palette.render();
}

function applySnapshot(type, data) {
  if (data.stencilDelta) {
    graphics('ShapeLibrary.sync', data.stencilDelta);
    delete data.stencilDelta;
  }
  const reset = type === 'reset' || !state || state.activePage !== data.activePage,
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
    focusMember = null;
    RulerGuides.cancel();
    endTile();
    if (drag) drop(true);
    dlg.close();
    menu.hidden = true;
    tool = 'pointer';
    from = null;
    drag = null;
    panel = 'props';
    smallScreen();
    setTool('pointer', false);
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
  if (reset)
    requestAnimationFrame(() =>
      $('.page-list [aria-current]')?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' }),
    );
  if (focusMember && state.selected.length === 1 && state.selected[0] === focusMember) {
    focusMember = null;
    focusInspector();
  }
  if (type === 'pair' && !dlg.open) agents();
  else if (dlg.open && dialogType === 'agent') agents();
  else if (dlg.open && dialogType === 'plugins') plugins();
}

window.scidrawCanvas = { command, checks, tip, setGridPrefs, setSnapping, setShapePrefs, applySnapshot };
