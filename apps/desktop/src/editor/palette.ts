import { keyLabel, locale, tr, th } from '../i18n.ts';
import type { Card } from './model';
import { $, dlg, esc, icon, button, ib, fmt } from './elements';
import { graphics } from './graphics';
import { view, state, tip } from './session';

type Entry = Card | number;

// Translate only the built-in library. Plug-in labels and IDs are user data.
export const cardLabel = (c: Card) => (c.type.startsWith('core.') ? tr(c.label) : c.label);
export const sourceLabel = (s: string) =>
  s
    .split(' · ')
    .map((word) => tr(word))
    .join(' · ');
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
  return { items, runs, cards, get, category, sourceOf };
})();
function thumb(c: Card) {
  return graphics('art.thumb', c);
}
export const Palette = (() => {
  const pageSize = 32;
  const section = $('#left section');
  const special = {
    get favorites() {
      return tr('我的收藏');
    },
    get recent() {
      return tr('最近使用');
    },
  };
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
  const format = (n: number) => n.toLocaleString(locale());
  const fold = (s: string) =>
    s
      .normalize('NFKC')
      .toLowerCase()
      .replace(/[\s_.\-/]+/g, '');
  let localIndex: { names: string[]; groups: string[] } | undefined;
  function localizedIndex() {
    return (localIndex ??= {
      names: graphics('ShapeLibrary.commonLabels').map((name) => fold(tr(name))),
      groups: ShapeLibrary.runs.map(([group, source]) => fold(tr(group) + ' ' + sourceLabel(source))),
    });
  }
  function filterItems(pool: Entry[], tokens: string[]) {
    if (!tokens.length) return source ? pool.filter((c) => ShapeLibrary.sourceOf(c) === source) : pool;
    const scores = isSpecial(group) ? null : graphics('ShapeLibrary.ranks', tokens);
    const localized = scores && locale() !== 'zh-CN' ? localizedIndex() : undefined;
    const phrase = tokens.join('');
    const buckets: Entry[][] = [[], [], []];
    for (const c of pool) {
      if (source && ShapeLibrary.sourceOf(c) !== source) continue;
      let score;
      if (typeof c === 'number') {
        score = scores?.[c] ?? 3;
        if (localized && score > 0) {
          const name = localized.names[c] ?? '';
          const category = localized.groups[ShapeLibrary.items[c]!]!;
          if (tokens.every((t) => name.includes(t) || category.includes(t))) {
            score = Math.min(score, name === phrase ? 0 : name.startsWith(phrase) ? 1 : 2);
          }
        }
      } else {
        if (!normalized.has(c.type)) {
          const tags = c.tags.join(' ');
          const aliases = c.type.startsWith('core.') ? tr(tags) : '';
          normalized.set(
            c.type,
            fold([cardLabel(c), c.label, c.type, c.source, c.group, tags, aliases].join(' ')),
          );
        }
        const words = normalized.get(c.type)!;
        if (!tokens.every((t) => words.includes(t))) continue;
        const label = fold(cardLabel(c));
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
    // Keep the original catalog and search indices intact. Show the fixed
    // and freely resizable variants together in the overview.
    const basic = groups.get('基础图元');
    if (basic) {
      const pair = ['core.lib-square', 'core.lib-circle'].map(lib).filter((c): c is Card => !!c);
      basic.splice(2, 0, ...pair);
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
      preview.innerHTML = `<div>${content}</div><b>${esc(cardLabel(c))}</b><small>${esc(c.source ? (c.type.startsWith('core.') ? sourceLabel(c.source) : c.source) + ' · ' : '')}${c.sizeMm.map(fmt).join(' × ')} mm</small>`;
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
      name = esc(cardLabel(c)),
      saved = state.shapePrefs.favorites.includes(c.type);
    const label = (saved ? tr('取消收藏') : tr('收藏')) + ' · ' + name;
    const graphic = c.type.startsWith('core.lib-') ? '' : thumb(c);
    return `<div class="shape-slot">
     <button class="tile" draggable="true" data-tile="${type}" aria-label="${name}" aria-description="${th('单击后在画布拖动绘制，双击直接插入')}">${graphic}${named ? `<span class="ellipsis">${name}</span>` : ''}</button>
     <button class="star" data-action="favorite" data-favorite="${type}" aria-pressed="${saved}" title="${label}" aria-label="${label}">${icon('star', 13)}</button>
     </div>`;
  }
  function row(items: Entry[], named = false) {
    return `<div class="group${named ? ' named' : ''}">${ShapeLibrary.cards(items)
      .map((c) => card(c, named))
      .join('')}</div>`;
  }
  function groupLabel(name: string, items: Entry[]) {
    return items.some((c) => typeof c === 'number' || c.type.startsWith('core.')) ? tr(name) : name;
  }
  function overview() {
    let html = '';
    for (const [category, items] of groups) {
      const heading = esc(groupLabel(category, items)),
        featured = category === '科研组件';
      const visible =
        category === '通用'
          ? ShapeLibrary.cards(items.slice(0, 14))
              .filter((c) => !['core.lib-square', 'core.lib-circle'].includes(c.type))
              .slice(0, 12)
          : items.slice(0, featured ? 4 : 12);
      const title =
        visible.length === items.length
          ? `<h3>${heading}</h3>`
          : `<button class="more-shapes" data-action="shapeGroup" data-group="${esc(category)}" title="${th('查看全部{0}', heading)}"><span class="grow ellipsis">${heading}</span><small>${format(items.length)}</small>${icon('next', 13)}</button>`;
      html += `<div class="shape-group">${title}${row(visible, featured)}</div>`;
    }
    return html;
  }
  function mount() {
    const total = format(all.length);
    const options = [
      ['', tr('全部分类 · {0}', total)],
      ...Array.from(groups, ([name, items]) => [
        name,
        `${groupLabel(name, items)} · ${format(items.length)}`,
      ]),
      ...Object.entries(special),
    ];
    section.innerHTML = `<div class="catalog-tools"><div class="search">${icon('find', 15)}<input type="search" value="${esc(search)}" id="query" aria-label="${th('搜索组件')}" placeholder="${th('搜索组件')}"><kbd>${keyLabel('⌘K')}</kbd></div>
     <div class="catalog-filter"><select id="library-group" aria-label="${th('组件分类')}">${options.map(([id, name]) => `<option value="${esc(id)}">${esc(name)}</option>`).join('')}</select>
     ${ib('favorites', tr('我的收藏'), 'star')}${ib('recent', tr('最近使用'), 'recent')}</div>
     <select id="library-source" aria-label="${th('组件子分类')}" hidden></select></div>
     <div id="tiles" aria-label="${th('图形列表')}"></div>
     <div id="library-pagebar" hidden></div>
     <div class="catalog-links">${button('plugins', tr('管理插件'), 'plugin', 'packlink')}${button('shapeNotices', tr('图形来源'), '', 'packlink')}</div>`;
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
    const builtInSources = new Set<string>();
    for (const item of groups.get(group) || []) {
      const name = ShapeLibrary.sourceOf(item);
      if (name) {
        sources.set(name, (sources.get(name) || 0) + 1);
        if (typeof item === 'number' || item.type.startsWith('core.')) builtInSources.add(name);
      }
    }
    select.hidden = sources.size < 2;
    if (!sources.has(source)) source = '';
    select.innerHTML =
      `<option value="">${th('全部子分类')}</option>` +
      Array.from(
        sources,
        ([name, n]) =>
          `<option value="${esc(name)}">${esc(builtInSources.has(name) ? sourceLabel(name) : name)} · ${format(n)}</option>`,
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
        ? tr('没有匹配的组件')
        : group === 'favorites'
          ? tr('移到图形上，点击星标即可收藏。')
          : tr('插入的组件会显示在这里。');
      results.innerHTML = items.length
        ? `<div class="shape-group"><div class="spread"><h3>${tokens.length ? tr('搜索结果') : isSpecial(group) ? special[group] : tr('图形')}</h3><small aria-live="polite">${th('{0} 项', format(found.length))}</small></div>${row(items)}</div>`
        : `<div class="palette-empty"><p>${empty}</p>${button('clearFilter', tr('查看全部分类'))}</div>`;
      if (pages > 1) {
        pager.hidden = false;
        pager.innerHTML =
          ib('libPrev', tr('上一页'), 'prev', false, page === 0) +
          `<label><input type="number" id="library-page" aria-label="${th('跳转页码')}" value="${page + 1}" min="1" max="${pages}"> / ${pages}</label>` +
          ib('libNext', tr('下一页'), 'next', false, page === pages - 1);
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
    refreshLanguage() {
      dismiss();
      normalized.clear();
      localIndex = undefined;
      painted = '';
      if ($('#tiles')) {
        const scroll = $('#tiles').scrollTop;
        mount();
        render();
        $('#tiles').scrollTop = scroll;
        lastScroll = scroll;
      }
    },
    step: (delta: number) => navigate(page + 1 + delta),
  };
})();
