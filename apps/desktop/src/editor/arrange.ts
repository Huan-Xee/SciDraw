import { tr, th } from '../i18n.ts';
import { titleWithKey } from '../shortcuts';
import { dlg } from './elements';
import { current, state, tip, dialogType, edit, show } from './session';
import type { Diagram, Op } from './model';

// Selection is expressed in existing node ids even when the UI treats an
// entire tree as one object. The Rust editor performs every geometry change.
export const SciArrange = (() => {
  const labels: Record<string, string> = {
    get group() {
      return tr('编组');
    },
    get ungroup() {
      return tr('取消编组');
    },
    get scale() {
      return tr('整体缩放');
    },
    get left() {
      return tr('左对齐');
    },
    get hCenter() {
      return tr('水平居中');
    },
    get right() {
      return tr('右对齐');
    },
    get top() {
      return tr('顶对齐');
    },
    get vCenter() {
      return tr('垂直居中');
    },
    get bottom() {
      return tr('底对齐');
    },
    get distributeX() {
      return tr('水平等距');
    },
    get distributeY() {
      return tr('垂直等距');
    },
    get sameWidth() {
      return tr('等宽');
    },
    get sameHeight() {
      return tr('等高');
    },
    get sameSize() {
      return tr('等尺寸');
    },
    get auto() {
      return tr('智能排版');
    },
    get grid() {
      return tr('矩阵排版');
    },
    get duplicate() {
      return tr('复制编组');
    },
    get delete() {
      return tr('删除编组');
    },
  };
  const paths: Record<string, string> = {
    group: 'M3 8V3H8 M16 3H21V8 M21 16V21H16 M8 21H3V16 M7 7H13V13H7Z M11 13V17H17V11H13',
    ungroup: 'M3 3H10V10H3Z M14 14H21V21H14Z M14 8L20 2 M15 2H20V7 M10 16L4 22 M4 17V22H9',
    left: 'M3 3V21 M7 6H21V10H7Z M7 14H16V18H7Z',
    hCenter: 'M12 2V6 M12 10V14 M12 18V22 M3 6H21V10H3Z M7 14H17V18H7Z',
    right: 'M21 3V21 M3 6H17V10H3Z M8 14H17V18H8Z',
    top: 'M3 3H21 M6 7H10V21H6Z M14 7H18V16H14Z',
    vCenter: 'M2 12H6 M10 12H14 M18 12H22 M6 3H10V21H6Z M14 7H18V17H14Z',
    bottom: 'M3 21H21 M6 3H10V17H6Z M14 8H18V17H14Z',
    distributeX: 'M2 4V20 M22 4V20 M6 8H9V16H6Z M15 5H18V19H15Z',
    distributeY: 'M4 2H20 M4 22H20 M8 6H16V9H8Z M5 15H19V18H5Z',
    auto: 'M2 9H8V15H2Z M16 3H22V9H16Z M16 15H22V21H16Z M8 12H12 M16 6H12V18H16',
    grid: 'M3 3H10V10H3Z M14 3H21V10H14Z M3 14H10V21H3Z M14 14H21V21H14Z',
  };
  const iconOnly = ['left', 'hCenter', 'right', 'top', 'vCenter', 'bottom'];

  function index(doc: Diagram) {
    const parent = new Map<string, string>();
    for (const group of doc.groups || []) {
      for (const child of group.members) parent.set(child, group.id);
    }
    const root = (key: string) => {
      let parentId = parent.get(key);
      while (parentId !== undefined) {
        key = parentId;
        parentId = parent.get(key);
      }
      return key;
    };
    return { parent, root };
  }

  function expand(doc: Diagram, ids: string[]) {
    if (!doc.groups?.length || !ids.length) return ids;
    const { root } = index(doc);
    const wanted = new Set(ids.map(root));
    const result = new Set(ids);
    for (const n of doc.nodes) if (wanted.has(root(n.id))) result.add(n.id);
    return [...result];
  }

  function toggle(doc: Diagram, selected: string[], key: string) {
    const members = new Set(expand(doc, [key]));
    if (selected.includes(key)) return selected.filter((id) => !members.has(id));
    return [...new Set([...selected, ...members])];
  }

  function isGrouped(doc: Diagram, id: string) {
    return doc.groups?.some((group) => group.members.includes(id)) || false;
  }

  function nodeIds(doc: Diagram, ids: string[]) {
    const nodes = new Set(doc.nodes.map((n) => n.id));
    return ids.filter((key) => nodes.has(key));
  }

  function move(doc: Diagram, ids: string[], ops: Op[]): Op[] {
    if (!doc.groups?.length || !ops?.length) return ops;
    const { parent } = index(doc);
    if (!ids.some((key) => parent.has(key))) return ops;
    const first = ops.find((op) => op.op === 'node.move');
    if (!first) return ops;
    return [{ op: 'group.move', ids: nodeIds(doc, ids), anchor: first.id, atMm: first.atMm }];
  }

  function selection() {
    const doc = current();
    const ids = nodeIds(doc, state.selected);
    const { parent, root } = index(doc);
    const groups = new Set(ids.filter((key) => parent.has(key)).map(root));
    const count = new Set(ids.map(root)).size;
    const all = !state.selected.length;
    const canArrange = (all ? new Set(doc.nodes.map((n) => root(n.id))).size : count) > 1;
    return { ids, count, groups, all, canArrange };
  }

  function run(k: string, input?: HTMLInputElement | null) {
    const label = labels[k];
    if (!label) return;
    const { ids, all, groups, count, canArrange } = selection();
    const automatic = k === 'auto' || k === 'grid';
    if (automatic && !canArrange) return tip(tr('请选中至少两个独立图形或组'), true);
    if (automatic && all) ids.push(...current().nodes.map((n) => n.id));
    if (!ids.length) return tip(tr('请先选择图形'), true);
    if (k === 'group' && count < 2) return tip(tr('请至少选择两个独立图形或组'), true);
    if (k === 'ungroup' && !groups.size) return tip(tr('请先选中一个编组'), true);
    const commands: Record<string, string> = {
      group: 'create',
      ungroup: 'release',
      duplicate: 'duplicate',
      delete: 'delete',
    };
    const cmd = commands[k];
    const op: Op = cmd ? { op: 'group.' + cmd, ids } : { op: 'arrange.selection', kind: k, ids };
    if (k === 'scale') {
      const percent = input?.valueAsNumber ?? NaN;
      if (!(percent >= 5 && percent <= 1000)) {
        tip(tr('请输入 5 到 1000 之间的百分比'), true);
        input?.focus();
        return;
      }
      op.factor = percent / 100;
    }
    if (dlg.open && dialogType === 'arrange') dlg.close();
    const ops = [];
    if (k === 'delete') {
      const selected = new Set(state.selected);
      for (const edge of current().edges) {
        if (selected.has(edge.id)) ops.push({ op: 'object.delete', id: edge.id });
      }
    }
    edit([...ops, op], label);
  }

  function content() {
    const { count, ids, groups, all, canArrange } = selection();
    const unit = (k: string, disabled = false, hint = labels[k]) => {
      const glyph = paths[k]
        ? `<svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[k]}"/></svg>`
        : '';
      return `<button type="button" data-arrange="${k}" title="${hint}" aria-label="${labels[k]}" ${disabled ? 'disabled' : ''}>${glyph}${iconOnly.includes(k) ? '' : labels[k]}</button>`;
    };
    const summary = groups.size
      ? tr('{0} 组 · {1} 个图形', groups.size, ids.length)
      : tr('{0} 个图形', ids.length);
    const layout = `<div class="arrange-unit">
      <div class="spread"><b>${th('自动布局')}</b><small>${all ? tr('整个画板') : tr('仅选中项')}</small></div>
      <div class="arrange-bar">
        ${unit('auto', !canArrange, tr('按连线从左至右排列，未连接或存在环路时按矩阵排列'))}
        ${unit('grid', !canArrange, tr('在当前画板内自动选择行数和列数'))}
      </div>
    </div>`;
    if (!ids.length) {
      return `<div class="arrange-tools">${layout}
        <p>${th('按住 Shift 多选图形，即可编组、对齐、分布或统一尺寸。')}</p>
      </div>`;
    }
    const guide = count > 1 ? tr('以首选为基准') : tr('选中另一项后可对齐');
    return `<div class="arrange-tools">
      <div class="arrange-unit">
        <div class="spread"><b>${th('组合')}</b><small>${summary}</small></div>
        <div class="arrange-bar">${unit('group', count < 2, titleWithKey(state.appPrefs.shortcuts, 'group', tr('编组')))}${unit('ungroup', !groups.size, titleWithKey(state.appPrefs.shortcuts, 'ungroup', tr('取消最外层编组')))}</div>
        <div class="arrange-scale">
          <label>${th('比例')}</label>
          <div><input type="number" data-arrange-scale aria-label="${th('整体缩放百分比')}" min="5" max="1000" step="any" value="100"><span>%</span></div>
          ${unit('scale', false, tr('以选区中心为基点，按比例缩放图形和未锁定的文字'))}
        </div>
      </div>
      <div class="arrange-unit">
        <div class="spread"><b>${th('对齐与尺寸')}</b><small>${guide}</small></div>
        <div class="arrange-bar arrange-align">${iconOnly.map((k) => unit(k, count < 2)).join('')}</div>
        <div class="arrange-bar">${['sameWidth', 'sameHeight', 'sameSize'].map((k) => unit(k, count < 2)).join('')}</div>
        <div class="arrange-bar">${unit('distributeX', count < 3, tr('水平等距分布至少需要三项'))}${unit('distributeY', count < 3, tr('垂直等距分布至少需要三项'))}</div>
      </div>
      ${layout}
    </div>`;
  }

  function render() {
    const panel = document.getElementById('arrange-panel');
    if (panel) panel.innerHTML = content();
  }

  function open() {
    show('arrange', tr('编组与排版'), content());
  }

  document.addEventListener('click', (event) => {
    if (!(event.target instanceof Element)) return;
    const btn = event.target.closest<HTMLButtonElement>('button[data-arrange]');
    if (!btn?.dataset.arrange || btn.disabled) return;
    run(
      btn.dataset.arrange,
      btn.closest('.arrange-tools')?.querySelector<HTMLInputElement>('[data-arrange-scale]'),
    );
  });
  document.addEventListener(
    'keydown',
    (event) => {
      if (
        event.isComposing ||
        event.key !== 'Enter' ||
        !(event.target instanceof HTMLInputElement) ||
        !event.target.matches('[data-arrange-scale]')
      )
        return;
      event.preventDefault();
      event.stopImmediatePropagation();
      run('scale', event.target);
    },
    true,
  );
  return { open, render, run, expand, toggle, isGrouped, move, index };
})();
