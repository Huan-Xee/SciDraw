import { defaults, displayKey, shortcut, titleWithKey } from '../shortcuts';
import { keyLabel, tr } from '../i18n.ts';
import { desk, canvas, menu, dlg, esc, icon } from './elements';
import { chosen, current, state, view, find, post, edit, tip } from './session';
import { SciArrange } from './arrange';
import { vertexCandidate } from './vertices';
import type { Item } from './model';

type Entry = [string, string, string, boolean?, string?];
const locked = (o: Item) => !!(o.locked || o.locks?.position);
const labels = (items: Item[]) => {
  const first = items[0];
  const single = items.length === 1;
  const nodes = items.filter((n) => !!n.type);
  const fixed = items.some(locked);
  const node = single && first?.type ? first : undefined;
  const allowColor = items.some((o) => !o.snapshot && !o.locks?.style && !o.locked);
  const editable = node && !fixed && !node.locks.params && !node.locks.style;
  const canNodes = !!nodes.length;
  const group = nodes.some((o) => SciArrange.isGrouped(current(), o.id));
  const order = canNodes && !fixed;
  const entries: Record<string, Entry> = {
    appearance: ['appearance', tr('设置外观'), 'palette', !allowColor],
    effects: ['effects', tr('效果'), 'effects', !allowColor || !canNodes],
    sampler: ['sampler', tr('吸管取色'), 'sampler', !allowColor],
    brush: ['brush', tr('格式刷'), 'brush', !single || !!first?.snapshot],
    transform: ['transform', tr('变换'), 'transform', !node || fixed],
    vertices: ['vertices', tr('编辑顶点'), 'vertices', !editable || !vertexCandidate(node)],
    duplicate: ['duplicate', tr('复制对象'), 'duplicate', !canNodes],
    delete: ['delete', tr('删除'), 'trash', fixed, '⌫'],
    copyStyle: ['copyStyle', tr('复制格式'), 'brush', !single || !!first?.snapshot],
    pasteStyle: ['pasteStyle', tr('粘贴格式'), 'brush', !allowColor],
    group: ['group', tr('编组'), 'group', nodes.length < 2],
    ungroup: ['ungroup', tr('取消编组'), 'group', !group],
    arrange: ['arrange', tr('编组与排版'), 'arrange', nodes.length < 2],
    front: ['front', tr('置于顶层'), 'front', !order],
    back: ['back', tr('置于底层'), 'back', !order],
    raise: ['raise', tr('上移一层'), 'up', !order],
    lower: ['lower', tr('下移一层'), 'down', !order],
    lockPosition: [
      'lockPosition',
      fixed ? tr('解锁位置和尺寸') : tr('固定位置和尺寸'),
      fixed ? 'unlock' : 'lock',
    ],
    lockParams: [
      'lockParams',
      node?.locks.params ? tr('解锁参数') : tr('锁定参数'),
      node?.locks.params ? 'unlock' : 'lock',
      !node,
    ],
    lockStyle: [
      'lockStyle',
      node?.locks.style ? tr('解锁外观') : tr('锁定外观'),
      node?.locks.style ? 'unlock' : 'lock',
      !node || !!node.snapshot,
    ],
    route: ['route', tr('恢复自动布线'), 'connect', fixed || !first?.from || !first.points.length],
    bend: ['bend', tr('添加折点'), 'plus', fixed],
    repeat: ['repeat', tr('重复上一次操作'), 'repeat', !state.canRepeat || !items.length],
    undo: ['undo', tr('撤销'), 'undo', !state.undo, keyLabel('⌘Z')],
    redo: ['redo', tr('重做'), 'redo', !state.redo, keyLabel('⇧⌘Z')],
    selectAll: ['selectAll', tr('全选'), 'pointer', !current().nodes.length && !current().edges.length],
    shape: ['shape', tr('矩形'), 'shape'],
    text: ['text', tr('文字'), 'text'],
    gridSettings: ['gridSettings', tr('标尺与网格设置'), 'lattice'],
    fit: ['fit', tr('适合窗口'), 'fit'],
    settings: ['settings', tr('设置…'), 'settings', false, keyLabel('⌘,')],
    more: ['more', tr('更多操作'), 'more'],
  };
  for (const [name, entry] of Object.entries(entries))
    if (Object.hasOwn(defaults, name)) entry[4] = displayKey(shortcut(state.appPrefs.shortcuts, name));
  const small = !single
    ? ['arrange', group ? 'ungroup' : 'group']
    : node
      ? ['transform', ...(vertexCandidate(node) ? ['vertices'] : [])]
      : ['bend'];
  const bar = [
    'appearance',
    ...(canNodes ? ['effects'] : []),
    'sampler',
    'brush',
    '|',
    ...small,
    '|',
    ...(canNodes ? ['duplicate'] : []),
    'lockPosition',
    'more',
  ];
  const groups = !first
    ? [
        ['undo', 'redo', 'selectAll'],
        ['shape', 'text'],
        ['fit', 'gridSettings', 'settings'],
      ]
    : [
        [...(canNodes ? ['duplicate'] : []), 'repeat'],
        ['appearance', ...(canNodes ? ['effects'] : []), 'sampler', 'copyStyle', 'pasteStyle'],
        single && first.from
          ? ['bend', 'route']
          : node
            ? ['transform', ...(vertexCandidate(node) ? ['vertices'] : [])]
            : canNodes
              ? ['arrange', 'group', 'ungroup']
              : [],
        ...(canNodes ? [['front', 'raise', 'lower', 'back']] : []),
        ['lockPosition', ...(node ? ['lockParams', 'lockStyle'] : [])],
        ['delete'],
      ];
  return { entries, bar, groups };
};

export function createQuick(command: (action: string) => void, blocked: () => boolean) {
  const bar = document.createElement('div'),
    pop = document.createElement('div');
  bar.id = 'quickbar';
  bar.setAttribute('role', 'toolbar');
  bar.hidden = true;
  desk.append(bar);
  pop.id = 'context-actions';
  pop.setAttribute('role', 'menu');
  pop.hidden = true;
  document.body.append(pop);
  let expected: string[] = [];
  let pending = 0;
  let signature = '';
  let sheet = '';
  function hide() {
    pop.hidden = true;
    pop.replaceChildren();
    expected = [];
  }
  function draw() {
    pending = 0;
    const grips = canvas.querySelector<SVGGraphicsElement>('[data-grips]');
    if (
      !state ||
      !state.selected.length ||
      !state.appPrefs.quickbar ||
      !grips ||
      !pop.hidden ||
      view.tool !== 'pointer' ||
      blocked() ||
      view.drag?.moved ||
      dlg.open ||
      !menu.hidden
    ) {
      bar.hidden = true;
      return;
    }
    const ids = state.selected.join();
    const token = [
      ids,
      state.doc.documentId,
      state.doc.revision,
      state.activePage,
      document.documentElement.lang,
      JSON.stringify(state.appPrefs.shortcuts),
    ].join('|');
    const area = desk.getBoundingClientRect();
    const bounds = grips.getBoundingClientRect();
    if (
      !bounds.width ||
      !bounds.height ||
      bounds.bottom < area.top ||
      bounds.top > area.bottom ||
      bounds.right < area.left ||
      bounds.left > area.right
    ) {
      bar.hidden = true;
      return;
    }
    if (token !== signature) {
      const { entries, bar: list } = labels(chosen());
      bar.setAttribute('aria-label', tr('浮动工具栏'));
      bar.innerHTML = list
        .map((key) => {
          if (key === '|') return '<i></i>';
          const [action, title, glyph, disabled] = entries[key]!;
          return `<button type="button" data-quick="${action}" title="${esc(titleWithKey(state.appPrefs.shortcuts, action, title))}" aria-label="${esc(title)}" ${disabled ? 'disabled' : ''}>${icon(glyph, 16)}</button>`;
        })
        .join('');
      signature = token;
    }
    bar.hidden = false;
    const inset = state.gridPrefs.rulers ? 29 : 6;
    const x = Math.max(
      inset,
      Math.min(
        (bounds.left + bounds.right - bar.offsetWidth) / 2 - area.left,
        area.width - bar.offsetWidth - 7,
      ),
    );
    const top = bounds.top - area.top - bar.offsetHeight - 10;
    const bottom = bounds.bottom - area.top + 10;
    const fitsBelow = bottom + bar.offsetHeight < area.height - 7;
    let y = top >= inset ? top : fitsBelow ? bottom : inset;
    // Probe only when both positions fit. No traversal of large scenes.
    if (fitsBelow && top >= inset) {
      const busy = (offset: number) =>
        [0.1, 0.3, 0.5, 0.7, 0.9].some((fraction) =>
          document
            .elementsFromPoint(
              area.left + x + bar.offsetWidth * fraction,
              area.top + offset + bar.offsetHeight / 2,
            )
            .some((el) => el.closest('#canvas [data-id]')),
        );
      if (busy(top) && !busy(bottom)) y = bottom;
    }
    bar.style.left = Math.round(x) + 'px';
    bar.style.top = Math.round(y) + 'px';
  }
  function refresh() {
    if (!pending) pending = requestAnimationFrame(draw);
    if (
      state &&
      !pop.hidden &&
      sheet !== [state.doc.documentId, state.activePage, state.doc.revision].join('/')
    )
      hide();
  }
  function execute(action: string, el: HTMLElement) {
    if (action === 'more') {
      const r = el.getBoundingClientRect();
      return show(r.left, r.bottom + 5, state.selected);
    }
    if (!pop.hidden && expected.join() !== state.selected.join()) {
      hide();
      refresh();
      return;
    }
    hide();
    desk.focus();
    command(action);
    refresh();
  }
  for (const el of [bar, pop]) {
    el.addEventListener('pointerdown', (e) => e.stopPropagation());
    el.addEventListener('click', (e) => {
      e.stopPropagation();
      const b = e.target instanceof Element && e.target.closest<HTMLButtonElement>('button[data-quick]');
      if (b && !b.disabled) execute(b.dataset.quick!, b);
    });
    el.addEventListener('dblclick', (e) => e.stopPropagation());
    el.addEventListener('contextmenu', (e) => e.preventDefault());
  }
  function show(x: number, y: number, ids: string[], keyboard = false) {
    if (dlg.open || !state) return;
    expected = [...ids];
    sheet = [state.doc.documentId, state.activePage, state.doc.revision].join('/');
    const list = ids.map(find).filter((v): v is Item => !!v);
    const { entries, groups } = labels(list);
    pop.setAttribute('aria-label', tr('更多操作'));
    pop.innerHTML = groups
      .filter((g) => g.length)
      .map((g) =>
        g
          .map((k) => {
            const [act, label, glyph, disabled, hint] = entries[k]!;
            return `<button type="button" role="menuitem" data-quick="${act}" ${disabled ? 'disabled' : ''}>
        ${icon(glyph, 15)}<span>${esc(label)}</span>${hint ? `<kbd>${esc(hint)}</kbd>` : ''}</button>`;
          })
          .join(''),
      )
      .join('<hr>');
    pop.hidden = false;
    pop.scrollTop = 0;
    pop.style.left = Math.max(6, Math.min(x, innerWidth - pop.offsetWidth - 6)) + 'px';
    pop.style.top = Math.max(6, Math.min(y, innerHeight - pop.offsetHeight - 6)) + 'px';
    bar.hidden = true;
    if (keyboard) pop.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus();
  }
  desk.addEventListener('contextmenu', (e) => {
    if (
      !state ||
      !(e.target instanceof Element) ||
      e.target.closest('.ruler,#quickbar,#color-target,#vertex-panel')
    )
      return;
    e.preventDefault();
    if (view.drag) return;
    if (blocked() || view.tool !== 'pointer') command('pointer');
    const item = e.target.closest<SVGElement>('[data-id]')?.dataset.id;
    const ids = item
      ? state.selected.includes(item)
        ? state.selected
        : SciArrange.expand(current(), [item])
      : [];
    if (ids.join() !== state.selected.join()) post('select', { ids });
    menu.hidden = true;
    desk.focus();
    show(e.clientX, e.clientY, ids);
  });
  document.addEventListener(
    'pointerdown',
    (e) => {
      if (!pop.hidden && e.target instanceof Node && !pop.contains(e.target)) {
        hide();
        refresh();
      }
    },
    true,
  );
  document.addEventListener(
    'keydown',
    (e) => {
      if (e.isComposing || e.keyCode === 229 || dlg.open || !state) return;
      const keyboard = e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey);
      if (
        keyboard &&
        e.target instanceof Element &&
        !e.target.closest('input,textarea,select,[contenteditable]')
      ) {
        e.preventDefault();
        e.stopImmediatePropagation();
        const r = (bar.hidden ? desk : bar).getBoundingClientRect();
        show(r.left + r.width / 2, r.top + r.height / 2, state.selected, true);
      } else if (!pop.hidden) {
        const buttons = Array.from(pop.querySelectorAll<HTMLButtonElement>('button:not(:disabled)'));
        const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
        if (e.key === 'Escape' || e.key === 'Tab') {
          hide();
          desk.focus();
          refresh();
        } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
          const next = i < 0 ? 0 : (i + (e.key === 'ArrowUp' ? -1 : 1) + buttons.length) % buttons.length;
          buttons[next]?.focus();
        } else if (e.key === 'Enter' || e.key === ' ') {
          buttons[i]?.click();
        } else return;
        e.stopImmediatePropagation();
        e.preventDefault();
      }
    },
    true,
  );
  window.addEventListener('resize', () => {
    hide();
    refresh();
  });
  window.addEventListener('blur', () => {
    hide();
    refresh();
  });
  dlg.addEventListener('close', refresh);
  function run(k: string) {
    const items = chosen();
    switch (k) {
      case 'repeat':
        if (!state.canRepeat || !items.length) tip(tr('暂无可重复的操作'));
        else edit([{ op: 'editor.repeat' }], tr('重复上一次操作'));
        return true;
      case 'selectAll':
        post('select', { ids: [...current().order, ...current().edges.map((o) => o.id)] });
        return true;
      case 'lockPosition': {
        const value = !items.some(locked);
        if (items.length)
          edit(
            items.map((n) => ({ op: 'lock.patch', id: n.id, patch: { position: value } })),
            tr('修改位置锁'),
          );
        return true;
      }
      case 'front':
      case 'back':
      case 'raise':
      case 'lower': {
        const ids = items.filter((o) => !o.from).map((o) => o.id);
        if (ids.length) edit([{ op: 'order.selection', ids, kind: k }], tr('调整图层顺序'));
        return true;
      }
    }
    return false;
  }
  return { refresh, run, hide };
}
