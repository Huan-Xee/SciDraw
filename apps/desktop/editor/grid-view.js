'use strict';

// These layers sit outside the artwork SVG. All distances share the canvas' mm origin.
const graphics = window.scidrawGraphics;
const GridView = (() => {
  const byId = (id) => document.getElementById(id);
  const desk = byId('desk'),
    board = byId('board'),
    grid = byId('paper-grid');
  const rx = byId('ruler-x'),
    ry = byId('ruler-y'),
    corner = byId('ruler-corner');
  const popover = byId('grid-popover');
  const button = () => document.querySelector('button[data-action="gridSettings"]');
  const size = 24;
  desk.style.setProperty('--ruler', size + 'px');
  let gridKey, originX, originY, extent, anchor;
  const tickKeys = new WeakMap();

  function paintGrid(b, unit, step) {
    const key = [b.widthMm, b.heightMm, unit, step].join('/');
    if (gridKey === key) return;
    grid.innerHTML = graphics('view.grid', b, unit, step);
    gridKey = key;
  }
  function ticks(el, origin, length, mm, unit) {
    // A selection update does not change the scale. Panning on one axis
    // leaves the other axis untouched, including its existing SVG nodes.
    const svg = el.querySelector('svg');
    const key = [origin, length, mm, unit].join('/');
    if (tickKeys.get(svg) === key) return;
    svg.innerHTML = graphics('view.ticks', el === rx, origin, length, mm, unit);
    tickKeys.set(svg, key);
  }
  function highlight(bounds, unit) {
    extent = bounds;
    if (rx.hidden) return;
    const x = rx.querySelector('i'),
      y = ry.querySelector('i');
    x.hidden = y.hidden = !bounds;
    if (!bounds) return;
    const [left, width, top, height] = graphics('view.highlight', bounds, unit, originX, originY);
    x.style.left = left + 'px';
    x.style.width = width + 'px';
    y.style.top = top + 'px';
    y.style.height = height + 'px';
  }
  function render(prefs, b, unit) {
    grid.hidden = !prefs.visible;
    if (prefs.visible) paintGrid(b, unit, prefs.step);
    else if (gridKey !== undefined) {
      grid.replaceChildren();
      gridKey = undefined;
    }
    rx.hidden = ry.hidden = corner.hidden = !prefs.rulers;
    if (!prefs.rulers) return;
    const r = board.getBoundingClientRect(),
      x = rx.getBoundingClientRect(),
      y = ry.getBoundingClientRect();
    [originX, originY] = graphics('view.origin', r.left, r.top, x.left, y.top);
    ticks(rx, originX, x.width, b.widthMm, unit);
    ticks(ry, originY, y.height, b.heightMm, unit);
    highlight(extent, unit);
  }
  function track(e) {
    if (rx.hidden) return;
    const x = rx.querySelector('b'),
      y = ry.querySelector('b');
    x.hidden = y.hidden = !e;
    if (!e) return;
    const r = desk.getBoundingClientRect();
    const [left, top] = graphics('view.track', e.clientX, e.clientY, r.left, r.top);
    x.style.left = left + 'px';
    y.style.top = top + 'px';
  }
  desk.addEventListener('pointermove', track);
  desk.addEventListener('dragover', track);
  desk.addEventListener('pointerleave', () => track(null));
  document.addEventListener('dragend', () => track(null));

  function controls(prefs) {
    byId('rulers-visible').checked = prefs.rulers;
    byId('grid-visible').checked = prefs.visible;
    byId('grid-step').value = String(prefs.step);
    document.querySelector('[data-action="gridSnap"]').setAttribute('aria-checked', String(prefs.snap));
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
  function toggle(el) {
    if (!popover.hidden) return close();
    anchor = el;
    popover.hidden = false;
    button().setAttribute('aria-expanded', 'true');
    place();
  }
  window.addEventListener('resize', place);
  document.addEventListener('pointerdown', (e) => {
    if (!popover.hidden && !e.target.closest('#grid-popover, #ruler-corner, [data-action="gridSettings"]'))
      close();
  });
  return { size, render, highlight, controls, toggle, close };
})();
