import type { Card } from './model';
import { $, dlg, esc, icon, button, ib, fmt } from './elements';
import { graphics } from './graphics';
import { view, state, tip } from './session';

type Entry = Card | number;
let search = '';
export const lib = (t?: string) =>
  t ? ShapeLibrary.get(t) || state.catalog.find((c) => c.type === t) : undefined;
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
  const category = (id: number) => runs[items[id]!]![0];
  const sourceOf = (c: Entry) => (typeof c === 'number' ? runs[items[c]!]![1] : c.source);
  function cards(entries: Entry[]): Card[] {
    const ids = entries.filter((c) => typeof c === 'number');
    if (!ids.length) return entries as Card[];
    const page = graphics('ShapeLibrary.cards', ids);
    let next = 0;
    return entries.map((c) => (typeof c === 'number' ? page[next++]! : c));
  }
  function get(type: string) {
    if (
      type?.startsWith('core.lib-') ||
      type === 'core.vector' ||
      type === 'core.chart' ||
      type === 'core.photo'
    )
      return graphics('ShapeLibrary.get', type);
  }
  return { items, cards, get, category, sourceOf };
})();
function thumb(c: Card) {
  return graphics('art.thumb', c);
}
export const Palette = (() => {
  const pageSize = 32;
  const section = $('#left section');
  const special = { favorites: '我的收藏', recent: '最近使用' };
  const isSpecial = (name: string): name is keyof typeof special => Object.hasOwn(special, name);
  let group = '',
    source = '',
    page = 0,
    signature = '',
    painted = '',
    lastScroll = 0;
  let groups = new Map<string, Entry[]>(),
    all: Entry[] = [],
    normalized = new Map<string, string>();
  const format = (n: number) => n.toLocaleString('en-US');
  const fold = (s: string) =>
    s
      .normalize('NFKC')
      .toLowerCase()
      .replace(/[\s_.\-/]+/g, '');
  function filterItems(pool: Entry[], tokens: string[]) {
    if (!tokens.length) return source ? pool.filter((c) => ShapeLibrary.sourceOf(c) === source) : pool;
    const scores = isSpecial(group) ? null : graphics('ShapeLibrary.ranks', tokens);
    const phrase = tokens.join('');
    const buckets: Entry[][] = [[], [], []];
    for (const c of pool) {
      if (source && ShapeLibrary.sourceOf(c) !== source) continue;
      let score;
      if (typeof c === 'number') score = scores?.[c] ?? 3;
      else {
        if (!normalized.has(c.type))
          normalized.set(c.type, fold([c.label, c.type, c.source, c.group, ...c.tags].join(' ')));
        const words = normalized.get(c.type)!;
        if (!tokens.every((t) => words.includes(t))) continue;
        const label = fold(c.label);
        score = label === phrase ? 0 : label.startsWith(phrase) ? 1 : 2;
      }
      if (score < 3) buckets[score]!.push(c);
    }
    return buckets.flat();
  }
  function index() {
    // The static library lives locally, independently of document updates and installed packs.
    const key = JSON.stringify(state.catalog.map((c) => [c.type, c.digest]));
    if (signature === key) return;
    signature = key;
    groups = new Map<string, Entry[]>();
    all = [...state.catalog];
    for (let i = 0; i < ShapeLibrary.items.length; ++i) all.push(i);
    normalized.clear();
    for (const c of all) {
      const category =
        typeof c === 'number'
          ? ShapeLibrary.category(c)
          : c.group || c.source || (c.tags.includes('基础') ? '基础图元' : '科研组件');
      if (!groups.has(category)) groups.set(category, []);
      groups.get(category)!.push(c);
    }
    if (!isSpecial(group) && !groups.has(group)) group = source = '';
    if ($('#tiles')) mount();
  }
  const preview = document.createElement('div');
  preview.id = 'shape-preview';
  preview.setAttribute('aria-hidden', 'true');
  preview.hidden = true;
  document.body.appendChild(preview);
  let previewTimer: number | undefined;
  let hoverGeneration = 0;
  function dismiss() {
    ++hoverGeneration;
    clearTimeout(previewTimer);
    preview.hidden = true;
    preview.replaceChildren();
  }
  function display(e: PointerEvent | FocusEvent) {
    if (!(e.target instanceof Element)) return;
    const target = e.target.closest<HTMLElement>('[data-tile]');
    if (!target || (e.relatedTarget instanceof Node && target.contains(e.relatedTarget))) return;
    dismiss();
    const generation = hoverGeneration;
    previewTimer = window.setTimeout(async () => {
      if (!target.isConnected || view.hoverTile || view.drag || dlg.open) return;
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
      if (generation !== hoverGeneration || !target.isConnected || view.hoverTile || view.drag || dlg.open)
        return;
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
  const visible = new WeakSet<Element>();
  const pending = new Set<Element>();
  let fetching = false;
  async function loadThumbnails() {
    if (fetching) return;
    fetching = true;
    try {
      while (pending.size) {
        const batch = Array.from(pending).slice(0, 48);
        for (const el of batch) pending.delete(el);
        const icons = await window.scidrawThumbnails(batch.map((el) => el.getAttribute('data-tile')!));
        batch.forEach((el, i) => {
          if (visible.has(el) && el.isConnected && !el.querySelector('svg'))
            el.insertAdjacentHTML('afterbegin', icons[i]!);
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
  function card(c: Card, named: boolean) {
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
  function row(items: Entry[], named = false) {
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
    $<HTMLSelectElement>('#library-group').value = group;
    for (const mode of Object.keys(special)) {
      const btn = section.querySelector(`[data-action="${mode}"]`);
      btn?.setAttribute('aria-pressed', String(mode === group));
    }
    const select = $<HTMLSelectElement>('#library-source');
    const sources = new Map<string, number>();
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
    if (view.slot !== 'library') return;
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
    if ($<HTMLInputElement>('#query').value !== search) $<HTMLInputElement>('#query').value = search;
    filters();
    const tokens = search.trim().split(/\s+/).map(fold).filter(Boolean);
    if (!tokens.length) normalized.clear();
    pager.hidden = true;
    if (!group && !tokens.length) results.innerHTML = overview();
    else {
      const pool = isSpecial(group)
        ? state.shapePrefs[group].map(lib).filter((c): c is Card => !!c)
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
        ? `<div class="shape-group"><div class="spread"><h3>${tokens.length ? '搜索结果' : isSpecial(group) ? special[group] : '图形'}</h3><small aria-live="polite">${format(found.length)} 项</small></div>${row(items)}</div>`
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
  function navigate(value: number) {
    const max = +$<HTMLInputElement>('#library-page').max;
    page = Number.isInteger(value) && value > 0 ? Math.min(value, max) - 1 : page;
    $<HTMLInputElement>('#library-page').value = String(page + 1);
    render(true);
  }
  section.addEventListener('change', (e) => {
    if (!(e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement)) return;
    const { id, value } = e.target;
    if (id === 'library-group') browse(value, '', search);
    if (id === 'library-source') browse(group, value, search);
    if (id === 'library-page') navigate(Number(value));
  });
  section.addEventListener('input', (e) => {
    if (e.target instanceof HTMLInputElement && e.target.id === 'query')
      browse(group, source, e.target.value);
  });
  function toggle(mode: string) {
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
  return {
    render,
    browse,
    toggle,
    navigate,
    hide,
    show,
    step: (delta: number) => navigate(page + 1 + delta),
  };
})();
