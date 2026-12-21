import { tr } from '../i18n.ts';
import { $, canvas, desk, fmt, icon } from './elements';
import { graphics } from './graphics';
import { cardLabel, lib } from './palette';
import type { Card, Point, Sketch } from './model';
import { current, paper, post, view, state } from './session';
import { RulerGuides } from './workspace';

type Options = {
  clear: () => void;
  guides: (list: unknown[], bypass: boolean) => void;
  grid: (axes?: string[], x?: number, y?: number, bypass?: boolean) => void;
  insert: (type: string, xy?: Point, bypass?: boolean) => void;
};

// Keep one cursor and one gesture overlay outside the scene. A single click
// is reversible until pointerup on the page or a double click in the palette.
export function createSketch(options: Options) {
  const cursor = document.createElement('div');
  cursor.id = 'shape-cursor';
  cursor.setAttribute('aria-hidden', 'true');
  cursor.hidden = true;
  document.body.append(cursor);
  const hint = $('#hint');
  let tile: HTMLElement | null = null;
  let type = '';
  let card: Card | undefined;
  let ghost: SVGSVGElement | undefined;
  function setGhost(thumb: SVGSVGElement | null) {
    if (!thumb) return;
    ghost = thumb.cloneNode(true) as SVGSVGElement;
    ghost.id = 'sketch-ghost';
    if (thumb.dataset.frame) ghost.setAttribute('viewBox', thumb.dataset.frame);
    ghost.setAttribute('preserveAspectRatio', 'none');
  }
  let locked = false;
  let cursorText: HTMLElement | null = null;
  let activeDoc = '';
  let lastShift = false;

  function stop() {
    if (!type) return;
    tile?.classList.remove('drawing');
    if (tile?.matches('[data-tile]')) tile.removeAttribute('aria-pressed');
    tile = null;
    cursor.hidden = true;
    cursor.replaceChildren();
    cursorText = null;
    card = undefined;
    ghost = undefined;
    desk.classList.remove('draw-tool');
    hint.hidden = true;
    type = '';
    options.clear();
  }
  function move(e: MouseEvent) {
    if (!type) return;
    const hide = view.space || (view.drag && view.drag.mode !== 'sketch');
    cursor.hidden = !!hide;
    if (hide) return;
    const start = view.drag?.mode === 'sketch' ? view.drag.px : undefined;
    const left = e.clientX > innerWidth - 174 || (start && e.clientX > 174 && e.clientX < start[0]);
    const top = e.clientY > innerHeight - 56 || (start && e.clientY > 56 && e.clientY < start[1]);
    cursor.style.transform = `translate3d(${e.clientX + (left ? -14 : 14)}px,${e.clientY + (top ? -15 : 15)}px,0) translate(${left ? '-100%' : '0'},${top ? '-100%' : '0'})`;
    if (lastShift !== e.shiftKey && !view.drag) describe(e.shiftKey);
  }
  function describe(shift: boolean) {
    lastShift = shift;
    const c = card;
    if (!c || !cursorText) return;
    const sized = type.startsWith('core.');
    const keep = locked !== shift;
    cursorText.textContent = cardLabel(c);
    cursor.dataset.locked = String(!sized || keep);
    hint.textContent = sized
      ? [keep ? tr('锁定宽高比') : tr('自由绘制'), tr('拖动绘制 · Shift 切换比例 · Esc 取消')].join('  ·  ')
      : tr('单击放置 · Esc 取消');
  }
  function arm(button: HTMLElement, name: string, e: MouseEvent) {
    stop();
    const c = lib(name);
    if (!c) return;
    type = name;
    card = c;
    activeDoc = current().documentId;
    locked = graphics('constrained', c);
    tile = button;
    button.classList.add('drawing');
    if (button.matches('[data-tile]')) button.setAttribute('aria-pressed', 'true');
    desk.classList.add('draw-tool');
    hint.hidden = false;
    const art =
      button.querySelector('svg')?.outerHTML ||
      (!name.startsWith('core.lib-') ? graphics('art.thumb', c) : icon('shape'));
    cursor.innerHTML = '<div class="draw-sample">' + art + '</div><span></span>' + icon('lock', 12);
    cursorText = cursor.querySelector('span');
    if (name.startsWith('core.lib-')) setGhost(cursor.querySelector('svg'));
    // Only request artwork for one card if its lazy thumbnail hasn't arrived.
    if (name.startsWith('core.lib-') && !button.querySelector('svg')) {
      const sample = cursor.firstElementChild!;
      void window
        .scidrawThumbnails([name])
        .then(([markup]) => {
          if (sample.isConnected && markup) {
            sample.innerHTML = markup;
            setGhost(sample.querySelector('svg'));
            if (view.drag?.mode === 'sketch' && view.drag.moved) preview(view.drag);
          }
        })
        .catch(() => {});
    }
    describe(e.shiftKey);
    move(e);
  }
  function start(e: PointerEvent, point: Point) {
    if (!type || view.space) return false;
    e.preventDefault();
    if (document.activeElement !== desk) desk.focus();
    const [x, y] = point;
    if (x < 0 || y < 0 || x > paper().widthMm || y > paper().heightMm) return true;
    view.drag = {
      mode: 'sketch',
      type,
      start: point,
      end: point,
      px: [e.clientX, e.clientY],
      option: e.altKey,
      shift: e.shiftKey,
      revision: current().revision,
    };
    if (desk.hasPointerCapture?.(e.pointerId) === false && e.isTrusted) desk.setPointerCapture(e.pointerId);
    return true;
  }
  function preview(t: Sketch) {
    options.clear();
    t.ops = undefined;
    const c = card;
    if (!c || t.type !== type || current().revision !== t.revision || !type.startsWith('core.')) return;
    const result = graphics(
      'gesture.sketch',
      RulerGuides.snapDoc(),
      c,
      t.start,
      t.end,
      view.unit,
      state.snapEnabled && !t.option,
      state.gridPrefs.snap && !t.option ? state.gridPrefs.step : 0,
      t.shift,
    );
    if (!result) return;
    t.ops = result.ops;
    if (t.shift !== lastShift) describe(t.shift);
    cursor.dataset.locked = String(result.locked);
    if (cursorText) cursorText.textContent = `${fmt(result.w)} × ${fmt(result.h)} mm`;
    if (ghost) {
      for (const [key, value] of Object.entries({
        x: result.x,
        y: result.y,
        width: result.w,
        height: result.h,
      }))
        ghost.setAttribute(key, String(value));
      canvas.appendChild(ghost);
    } else {
      canvas.insertAdjacentHTML('beforeend', graphics('art.sketch', c, result));
    }
    canvas.insertAdjacentHTML('beforeend', graphics('overlay.placement', result, view.unit));
    options.guides(result.guides, t.option);
    options.grid(result.gridAxes, result.point[0], result.point[1], t.option);
  }
  function finish(t: Sketch, cancel: boolean) {
    const c = lib(t.type);
    const valid = type === t.type && current().documentId === activeDoc && t.revision === current().revision;
    stop();
    if (!valid || cancel || !c) return;
    if (!t.moved || !t.type.startsWith('core.')) options.insert(t.type, t.end, t.option);
    else if (t.ops?.length)
      post('edit', { revision: t.revision, ops: t.ops, label: tr('绘制{0}', cardLabel(c)) });
  }
  window.addEventListener('blur', stop);
  document.addEventListener('pointerleave', () => {
    cursor.hidden = true;
  });
  return { arm, move, start, preview, finish, stop, describe, active: () => !!type };
}
