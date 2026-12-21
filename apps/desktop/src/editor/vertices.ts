import { tr } from '../i18n.ts';
import { $, canvas, desk, ib, button } from './elements';
import { graphics, type VertexOverlay } from './graphics';
import { chosen, edit, state, view, tip, current } from './session';
import type { Item, Shape, Point } from './model';

export function vertexCandidate(n?: Item): n is Shape {
  return (
    !!n?.type &&
    !n.snapshot &&
    (['core.shape', 'core.ellipse', 'core.vector'].includes(n.type) ||
      (n.type.startsWith('core.lib-') && !n.params.title))
  );
}

export function createVertexEditor() {
  let key = '',
    index = 0,
    control: number | undefined;
  let options: VertexOverlay | undefined;
  const panel = document.createElement('div');
  panel.id = 'vertex-panel';
  panel.hidden = true;
  panel.setAttribute('role', 'toolbar');
  desk.appendChild(panel);
  function stop() {
    key = '';
    options = undefined;
    panel.hidden = true;
    desk.classList.remove('edit-vertices');
    $('#vertex-grips')?.remove();
  }
  function paint(result: VertexOverlay) {
    $('#vertex-grips')?.remove();
    canvas.insertAdjacentHTML('beforeend', result.markup);
    options = result;
  }
  function refresh() {
    if (!key) return;
    const n = chosen()[0];
    if (
      state.selected.length !== 1 ||
      !vertexCandidate(n) ||
      n.id !== key ||
      n.locks.position ||
      n.locks.params ||
      n.locks.style
    )
      return stop();
    try {
      let data = graphics('art.vertices', n, index, view.unit);
      if (index >= data.count) {
        index = data.count - 1;
        data = graphics('art.vertices', n, index, view.unit);
      }
      paint(data);
      desk.classList.add('edit-vertices');
      panel.hidden = false;
      panel.setAttribute('aria-label', tr('编辑顶点'));
      panel.innerHTML =
        '<b>' +
        tr('顶点') +
        ' ' +
        (index + 1) +
        ' / ' +
        data.count +
        '</b>' +
        ib('vertexPrev', tr('上一个顶点'), 'prev') +
        ib('vertexNext', tr('下一个顶点'), 'next') +
        ib('vertexInsert', tr('添加顶点'), 'plus', false, !data.canSplit) +
        ib('vertexRemove', tr('删除顶点'), 'minus', false, !data.remove) +
        ib(
          'vertexCurve',
          data.curve ? tr('转为直线') : tr('转为曲线'),
          data.curve ? 'line' : 'curve',
          false,
          !data.canSplit,
        ) +
        button('vertexDone', tr('完成'), 'done', 'primary');
    } catch {
      stop();
      tip(tr('请选择基础图形或单路径矢量图形'), true);
    }
  }
  function begin() {
    const n = chosen()[0];
    if (!vertexCandidate(n) || state.selected.length !== 1)
      return tip(tr('请选择基础图形或单路径矢量图形'), true);
    if (n.locks.params || n.locks.position || n.locks.style) return tip(tr('请先解锁所选图形'), true);
    index = 0;
    control = undefined;
    key = n.id;
    desk.focus();
    refresh();
  }
  function apply(action: string, delta?: Point) {
    if (!key || !options || view.drag) return;
    if (action === 'remove' && !options.remove) return tip(tr('无法继续删除顶点'), true);
    if (action !== 'remove' && action !== 'move' && !options.canSplit) return;
    edit(
      [{ op: 'node.vertex', id: key, action, index, ...(delta ? { delta, control } : {}) }],
      tr('编辑顶点'),
    );
    control = undefined;
    desk.focus();
  }
  function run(k: string) {
    if (!key) return false;
    if (k === 'vertexDone') {
      stop();
      desk.focus();
    } else if (k === 'vertexInsert') apply('insert');
    else if (k === 'vertexRemove' || k === 'delete') apply('remove');
    else if (k === 'vertexCurve') apply(options?.curve ? 'line' : 'curve');
    else if (k === 'vertexPrev' || k === 'vertexNext') {
      const count = options?.count || 1;
      index = (count + index + (k === 'vertexPrev' ? -1 : 1)) % count;
      control = undefined;
      refresh();
      desk.focus();
    } else return false;
    return true;
  }
  function down(e: PointerEvent, start: Point) {
    if (!key || view.space || !(e.target instanceof Element)) return false;
    if (panel.contains(e.target)) return true;
    const hit = e.target.closest<SVGElement>('[data-vertex],[data-divide]');
    if (!hit) {
      stop();
      return false;
    }
    e.preventDefault();
    index = Number(hit.dataset.vertex ?? hit.dataset.divide);
    control = hit.dataset.control === undefined ? undefined : Number(hit.dataset.control);
    refresh();
    if (hit.dataset.divide !== undefined) apply('insert');
    else
      view.drag = {
        mode: 'vertex',
        start,
        px: [e.clientX, e.clientY],
        revision: current().revision,
        key,
        ids: [key],
        index,
        control,
        shift: e.shiftKey,
      };
    return true;
  }
  function keyboard(e: KeyboardEvent) {
    if (!key || e.ctrlKey || e.metaKey || e.altKey) return false;
    if (e.key === 'Enter') return run('vertexDone');
    if (e.key === 'Backspace' || e.key === 'Delete') return run('vertexRemove');
    if (e.key === 'Tab') return run(e.shiftKey ? 'vertexPrev' : 'vertexNext');
    if (e.key.startsWith('Arrow')) {
      apply('move', graphics('gesture.delta', null, null, e.key, e.shiftKey));
      return true;
    }
    return false;
  }
  return { active: () => !!key, begin, refresh, paint, down, keyboard, run, stop };
}
