import { $, board, desk } from './elements';
import { graphics } from './graphics';
import type { Board, Rect } from './model';
import type { GridPreferences } from '../editor';

type Bounds = Rect | null | undefined;

// These layers sit outside the artwork SVG. All distances share the canvas' mm origin.
export const GridView = (() => {
  const byId = <T extends HTMLElement = HTMLElement>(id: string) => $<T>('#' + id);
  const grid = byId('paper-grid');
  const rx = byId('ruler-x'),
    ry = byId('ruler-y'),
    corner = byId('ruler-corner');
  const popover = byId('grid-popover');
  const button = () => $<HTMLButtonElement>('button[data-action="gridSettings"]');
  const size = 24;
  desk.style.setProperty('--ruler', size + 'px');
  let gridKey: string | undefined,
    originX = 0,
    originY = 0,
    extent: Bounds,
    anchor: Element | undefined;
  const tickKeys = new WeakMap<SVGSVGElement, string>();
  // React keeps these elements mounted. Avoid selector lookups and repeated
  // hidden attribute changes during a drag.
  const marksX = $<SVGSVGElement>('#ruler-x svg'),
    marksY = $<SVGSVGElement>('#ruler-y svg');
  const extentX = $('#ruler-x i'),
    extentY = $('#ruler-y i');
  const cursorX = $('#ruler-x b'),
    cursorY = $('#ruler-y b');
  function hidden(el: HTMLElement, hide: boolean) {
    if (hide !== el.hidden) el.hidden = hide;
  }

  function paintGrid(b: Board, unit: number, step: number) {
    const key = [b.widthMm, b.heightMm, unit, step].join('/');
    if (gridKey === key) return;
    grid.innerHTML = graphics('view.grid', b, unit, step);
    gridKey = key;
  }
  function ticks(svg: SVGSVGElement, origin: number, length: number, mm: number, unit: number) {
    // A selection update does not change the scale. Panning on one axis
    // leaves the other axis untouched, including its existing SVG nodes.
    const key = [origin, length, mm, unit].join('/');
    if (tickKeys.get(svg) === key) return;
    svg.innerHTML = graphics('view.ticks', svg === marksX, origin, length, mm, unit);
    tickKeys.set(svg, key);
  }
  function highlight(bounds: Bounds, unit: number) {
    extent = bounds;
    if (rx.hidden) return;
    hidden(extentX, !bounds);
    hidden(extentY, !bounds);
    if (!bounds) return;
    const [left, width, top, height] = graphics('view.highlight', bounds, unit, originX, originY);
    extentX.style.left = left + 'px';
    extentX.style.width = width + 'px';
    extentY.style.top = top + 'px';
    extentY.style.height = height + 'px';
  }
  function render(prefs: GridPreferences, b: Board, unit: number) {
    hidden(grid, !prefs.visible);
    if (prefs.visible) paintGrid(b, unit, prefs.step);
    else if (gridKey !== undefined) {
      grid.replaceChildren();
      gridKey = undefined;
    }
    hidden(rx, !prefs.rulers);
    hidden(ry, !prefs.rulers);
    hidden(corner, !prefs.rulers);
    if (!prefs.rulers) {
      hidden(cursorX, true);
      hidden(cursorY, true);
      return;
    }
    const r = board.getBoundingClientRect(),
      x = rx.getBoundingClientRect(),
      y = ry.getBoundingClientRect();
    [originX, originY] = graphics('view.origin', r.left, r.top, x.left, y.top);
    ticks(marksX, originX, x.width, b.widthMm, unit);
    ticks(marksY, originY, y.height, b.heightMm, unit);
    highlight(extent, unit);
  }
  function track(e: MouseEvent | null) {
    if (rx.hidden) return;
    if (!e) {
      hidden(cursorX, true);
      hidden(cursorY, true);
      return;
    }
    const r = desk.getBoundingClientRect();
    const [left, top] = graphics('view.track', e.clientX, e.clientY, r.left, r.top);
    hidden(cursorX, false);
    hidden(cursorY, false);
    cursorX.style.left = left + 'px';
    cursorY.style.top = top + 'px';
  }
  desk.addEventListener('pointermove', track);
  desk.addEventListener('dragover', track);
  desk.addEventListener('pointerleave', () => track(null));
  document.addEventListener('dragend', () => track(null));

  function controls(prefs: GridPreferences) {
    byId<HTMLInputElement>('rulers-visible').checked = prefs.rulers;
    byId<HTMLInputElement>('grid-visible').checked = prefs.visible;
    byId<HTMLSelectElement>('grid-step').value = String(prefs.step);
    $('[data-action="gridSnap"]').setAttribute('aria-checked', String(prefs.snap));
    button().setAttribute('aria-expanded', String(!popover.hidden));
  }
  function close() {
    popover.hidden = true;
    button()?.setAttribute('aria-expanded', 'false');
  }
  function place() {
    if (popover.hidden) return;
    const fromCorner = anchor === corner && !corner.hidden;
    const r = (fromCorner ? corner : button()).getBoundingClientRect();
    const left = fromCorner ? r.left + 5 : r.right - popover.offsetWidth;
    popover.style.left = Math.max(8, Math.min(innerWidth - popover.offsetWidth - 8, left)) + 'px';
    popover.style.top = r.bottom + 6 + 'px';
  }
  function toggle(el?: Element) {
    if (!popover.hidden) return close();
    anchor = el;
    popover.hidden = false;
    button().setAttribute('aria-expanded', 'true');
    place();
  }
  window.addEventListener('resize', place);
  document.addEventListener('pointerdown', (e) => {
    if (
      !popover.hidden &&
      e.target instanceof Element &&
      !e.target.closest('#grid-popover, #ruler-corner, [data-action="gridSettings"]')
    )
      close();
  });
  return { size, render, highlight, controls, toggle, close };
})();
