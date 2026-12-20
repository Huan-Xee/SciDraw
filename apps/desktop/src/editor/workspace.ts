import { $, button, desk, dlg, esc } from './elements';
import { graphics } from './graphics';
import { GridView } from './grid-view';
import { cancel, current, dialogType, view, edit, paper, pointer, post, show, state, tip } from './session';

// All document changes go through the same native transactions as canvas edits.
// A switch is a navigation event. It must not consume an undo step.
export function pageLabel() {
  return state.pages?.find((page) => page.id === state.activePage)?.name || '画板 01';
}
export const Sheets = (() => {
  let dialogId: string, revision: number;
  function manage() {
    const pages = state.pages || [];
    const rows = pages
      .map((p, index) => {
        const attr = `data-page="${esc(p.id)}"`;
        const act = (key: string, title: string, glyph: string, disabled = false) =>
          button(key, '', glyph, 'icon', title, attr + (disabled ? ' disabled' : ''));
        return `<div class="sheet-row ${state.activePage === p.id ? 'current' : ''}">
        <button data-action="pageSwitch" ${attr} class="sheet-name" title="打开 ${esc(p.name)}">
          <span>${String(index + 1).padStart(2, '0')}</span>
          <span class="grow"><b class="ellipsis">${esc(p.name)}</b><small>${p.widthMm} × ${p.heightMm} mm</small></span>
        </button>
        ${act('pageUp', '上移', 'up', index === 0)}${act('pageDown', '下移', 'down', index === pages.length - 1)}
        ${act('pageRename', '重命名', 'edit')}${act('pageDuplicate', '复制画板', 'duplicate')}
        ${act('pageRemove', '删除画板', 'trash', pages.length === 1)}
      </div>`;
      })
      .join('');
    show(
      'pages',
      '管理画板',
      `<div class="sheet-rows">${rows}</div>
      <p>点击名称切换画板。保存工程与导出 draw.io 包含所有画板，PDF、SVG 和 PNG 只导出当前画板。</p>`,
      button('close', '完成', '', 'padded') + button('pageAdd', '新建画板', 'plus', 'primary'),
    );
  }
  function run(action: string, el?: HTMLElement | null) {
    const list = state.pages || [];
    const id = el?.dataset.page || state.activePage;
    const index = list.findIndex((p) => p.id === id);
    const entry = list[index];
    const submit = (kind: string, extra: Record<string, unknown> = {}) => {
      if (dlg.open) dlg.close();
      if (kind === 'switch' && state.activePage === id) return;
      post('page', { id, kind, revision: current().revision, ...extra });
    };
    if (view.drag || RulerGuides.busy()) return tip('请先结束拖动', true);
    GridView.close();
    switch (action) {
      case 'pages':
        return manage();
      case 'pageSwitch':
        return submit('switch');
      case 'pagePrevious':
      case 'pageNext': {
        const page = list[index + (action === 'pageNext' ? 1 : -1)];
        if (page) submit('switch', { id: page.id });
        else tip(action === 'pageNext' ? '已经是最后一页' : '已经是第一页');
        return;
      }
      case 'pageUp':
      case 'pageDown':
        return submit('move', { index: index + (action === 'pageUp' ? -1 : 1) });
      case 'pageDuplicate':
        return submit('duplicate');
      case 'pageAdd': {
        const names = new Set(list.map((page) => page.name));
        let counter = list.length + 1;
        let name;
        do {
          name = '画板 ' + String(counter++).padStart(2, '0');
        } while (names.has(name));
        show(
          'pageAdd',
          '新建画板',
          `<label>画板名称<input maxlength="80" id="sheet-name" value="${name}"></label>
          <div class="twocol"><label>宽度 · mm<input type="number" min="10" max="1000" step="0.1" id="sheet-w" value="${paper().widthMm}"></label>
            <label>高度 · mm<input type="number" min="10" max="1000" step="0.1" id="sheet-h" value="${paper().heightMm}"></label></div>`,
          cancel() + button('pageConfirm', '添加画板', 'plus', 'primary'),
        );
        break;
      }
      case 'pageRename':
        if (!entry) return;
        show(
          'pageRename',
          '重命名画板',
          `<label>画板名称<input id="sheet-name" maxlength="80" value="${esc(entry.name)}"></label>`,
          cancel() + button('pageConfirm', '确定', '', 'primary'),
        );
        break;
      case 'pageRemove':
        if (list.length < 2) return tip('请至少保留一张画板', true);
        if (!entry) return;
        show(
          'pageRemove',
          '删除画板',
          `<p>删除「${esc(entry.name)}」及其中的所有对象？本次操作可以撤销。</p>`,
          cancel() + button('pageConfirm', '删除画板', 'trash', 'primary remove-sheet'),
        );
        break;
      case 'pageConfirm': {
        if (revision !== current().revision) return tip('图稿已变化，请重新操作', true);
        const extra: { id: string; name?: string; widthMm?: number; heightMm?: number } = { id: dialogId };
        if (dialogType === 'pageRemove') return submit('remove', extra);
        extra.name = $<HTMLInputElement>('#sheet-name').value.trim();
        if (!extra.name) return tip('请输入画板名称', true);
        if (dialogType === 'pageRename') return submit('rename', extra);
        extra.widthMm = $<HTMLInputElement>('#sheet-w').valueAsNumber;
        extra.heightMm = $<HTMLInputElement>('#sheet-h').valueAsNumber;
        if (![extra.widthMm, extra.heightMm].every((n) => n >= 10 && n <= 1000))
          return tip('宽度和高度应在 10 至 1000 mm 之间', true);
        return submit('add', extra);
      }
      default:
        return;
    }
    dialogId = id;
    revision = current().revision;
    document.querySelector<HTMLInputElement>('#sheet-name')?.select();
  }
  return { run };
})();

// Keep ruler guides outside the SVG graphics tree. Their position is relative
// to the paper so ordinary pans do not create or reposition any DOM nodes.
interface GuideContext {
  revision: number;
  page: string;
  index: number | null;
}

interface GuideDrag extends GuideContext {
  axis: string;
  source: HTMLElement | null;
  ghost: HTMLDivElement;
  pointerId: number;
  x: number;
  y: number;
  outside: boolean;
  moved: boolean;
  mm: number;
}

export const RulerGuides = (() => {
  const layer = $('#reference-lines');
  const visible = $<HTMLInputElement>('#guides-visible');
  let active: GuideDrag | null = null,
    editing: GuideContext | null = null,
    drawn = '';
  const lines = () => current().guides || [];
  const snapDoc = () => (visible.checked || !lines().length ? current() : { ...current(), guides: [] });
  const limit = (axis: string) => (axis === 'x' ? paper().widthMm : paper().heightMm);
  const label = (axis: string) => (axis === 'x' ? '垂直' : '水平');
  const locate = (el: HTMLElement, axis: string, mm: number) => {
    el.style[axis === 'x' ? 'left' : 'top'] = graphics('view.guidePercent', mm, limit(axis)) + '%';
  };
  function render() {
    layer.hidden = !visible.checked;
    $<HTMLButtonElement>('[data-action="guideClear"]').disabled = lines().length === 0;
    const key = JSON.stringify([paper().widthMm, paper().heightMm, lines()]);
    if (key === drawn || active) return;
    drawn = key;
    layer.replaceChildren();
    lines().forEach(({ axis, mm }, i) => {
      const line = document.createElement('div');
      line.className = 'reference-line line-' + axis;
      line.dataset.guide = String(i);
      line.title = label(axis) + '参考线 · ' + mm + ' mm　双击修改，拖出画板删除';
      locate(line, axis, mm);
      layer.appendChild(line);
    });
  }
  const restore = () => {
    if (!active) return;
    const moved = active.moved;
    active.ghost.remove();
    if (active?.source) active.source.hidden = false;
    active = null;
    if (moved) drawn = '';
    if (state) render();
  };
  function drawPreview(e: PointerEvent) {
    const a = active;
    if (!a || a.pointerId !== e.pointerId) return;
    const pos = pointer(e);
    const raw = pos[a.axis === 'x' ? 0 : 1];
    a.outside = pos[0] < 0 || pos[1] < 0 || pos[0] > paper().widthMm || pos[1] > paper().heightMm;
    if (!a.moved) a.moved = graphics('view.drag', e.clientX, e.clientY, a.x, a.y, view.unit).started;
    if (!a.moved) return;
    a.mm = raw;
    if (a.source) a.source.hidden = true;
    a.ghost.hidden = false;
    a.ghost.classList.toggle('removing', a.outside);
    locate(a.ghost, a.axis, raw);
    if (a.ghost.firstChild)
      a.ghost.firstChild.textContent = a.outside ? (a.source ? '松开删除' : '移入画板') : raw + ' mm';
  }
  desk.addEventListener(
    'pointerdown',
    (e) => {
      if (!(e.target instanceof Element)) return;
      const ruler = e.target.closest('.ruler');
      const source = e.target.closest<HTMLElement>('[data-guide]');
      if (
        (!ruler && !source) ||
        !state ||
        e.button !== 0 ||
        view.drag ||
        view.tool !== 'pointer' ||
        view.space
      )
        return;
      e.stopPropagation();
      e.preventDefault();
      if (active) return;
      if (document.activeElement instanceof HTMLInputElement) document.activeElement.blur();
      const index = source ? Number(source.dataset.guide) : null;
      const axis = index !== null ? lines()[index]?.axis : ruler?.id === 'ruler-x' ? 'y' : 'x';
      if (!axis) return;
      visible.checked = true;
      render();
      const ghost = document.createElement('div');
      ghost.hidden = true;
      ghost.className = 'reference-line guide-ghost line-' + axis;
      ghost.appendChild(document.createElement('span'));
      layer.appendChild(ghost);
      active = {
        axis,
        index,
        source,
        ghost,
        pointerId: e.pointerId,
        moved: false,
        outside: false,
        mm: 0,
        x: e.clientX,
        y: e.clientY,
        revision: current().revision,
        page: state.activePage,
      };
      if (!source && e.isTrusted && desk.hasPointerCapture?.(e.pointerId) === false)
        desk.setPointerCapture(e.pointerId);
    },
    true,
  );
  window.addEventListener('pointermove', drawPreview);
  window.addEventListener('pointerup', (e) => {
    if (!active || e.pointerId !== active.pointerId) return;
    drawPreview(e);
    const a = active;
    restore();
    if (!a.moved || a.page !== state.activePage || a.revision !== current().revision) return;
    if (a.outside) {
      if (a.source) edit([{ op: 'guide.delete', index: a.index }], '删除参考线');
    } else if (!a.source) edit([{ op: 'guide.add', axis: a.axis, mm: a.mm }], '添加参考线');
    else if (a.index !== null && a.mm !== lines()[a.index]?.mm)
      edit([{ op: 'guide.move', index: a.index, mm: a.mm }], '移动参考线');
  });
  for (const event of ['pointercancel', 'blur'])
    window.addEventListener(event, () => {
      if (active) restore();
    });
  document.addEventListener(
    'keydown',
    (e) => {
      if (e.key === 'Escape' && active) {
        e.stopImmediatePropagation();
        e.preventDefault();
        restore();
      }
    },
    true,
  );
  visible.addEventListener('change', render);
  layer.addEventListener('dblclick', (e) => {
    if (!(e.target instanceof Element)) return;
    const line = e.target.closest<HTMLElement>('[data-guide]');
    if (line) dialog(Number(line.dataset.guide));
  });
  function dialog(index: number | null) {
    GridView.close();
    const guide = index === null ? undefined : lines()[index];
    editing = { index, revision: current().revision, page: state.activePage };
    show(
      'guide',
      guide ? '编辑参考线' : '添加参考线',
      `<div class="twocol"><label>方向<select id="guide-axis" ${guide ? 'disabled' : ''}>
        <option value="x">垂直</option><option value="y">水平</option></select></label>
        <label>位置 · mm<input id="guide-mm" type="number" min="0" step=".1"></label></div>
        <p>垂直线从左侧量起，水平线从顶部量起。参考线仅在编辑时可见。</p>`,
      (guide ? button('guideDelete', '删除', 'trash', 'danger') : '') +
        cancel() +
        button('guideConfirm', guide ? '确定' : '添加', '', 'primary'),
    );
    const axis = $<HTMLSelectElement>('#guide-axis'),
      input = $<HTMLInputElement>('#guide-mm');
    axis.value = guide?.axis || 'x';
    const change = () => {
      input.max = String(limit(axis.value));
      input.value = String(guide?.mm ?? limit(axis.value) / 2);
    };
    axis.onchange = change;
    change();
    input.select();
  }
  function run(k: string) {
    GridView.close();
    if (k === 'guideVisible') {
      visible.checked = !visible.checked;
      render();
      return;
    }
    if (k === 'guideClear') {
      if (lines().length) edit([{ op: 'guide.clear' }], '清空参考线');
      return;
    }
    if (k === 'guideAdd') return dialog(null);
    if (!editing || editing.page !== state.activePage || editing.revision !== current().revision)
      return tip('图稿已更新，请重试', true);
    const { index } = editing;
    if (k === 'guideDelete') edit([{ op: 'guide.delete', index }], '删除参考线');
    else {
      const axis = $<HTMLSelectElement>('#guide-axis').value,
        mm = $<HTMLInputElement>('#guide-mm').valueAsNumber;
      if (!(mm >= 0 && mm <= limit(axis))) return tip('位置必须在画板范围内', true);
      visible.checked = true;
      if (index === null) edit([{ op: 'guide.add', axis, mm }], '添加参考线');
      else if (mm !== lines()[index]?.mm) edit([{ op: 'guide.move', index, mm }], '移动参考线');
      render();
    }
    dlg.close();
  }
  return { render, run, snapDoc, cancel: restore, busy: () => !!active };
})();
