'use strict';

// These layers sit outside the artwork SVG. All distances share the canvas' mm origin.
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

  function paintGrid(b, unit, step) {
    const key = [b.widthMm, b.heightMm, unit, step].join('/');
    if (gridKey === key) return;
    gridKey = key;
    // Decimate only the display at low zoom. Use unrounded page coordinates
    // for every line so non-integral pixel spacing never accumulates drift.
    let pitch = step;
    while (pitch * unit < 4) pitch *= 2;
    const paths = ['', ''];
    for (const horizontal of [false, true]) {
      const limit = horizontal ? b.heightMm : b.widthMm;
      for (let i = 1; i * pitch < limit; i++) {
        const pos = (i * pitch * unit).toFixed(3);
        paths[i % 5 === 0 ? 1 : 0] += horizontal
          ? `M0 ${pos}H${b.widthMm * unit}`
          : `M${pos} 0V${b.heightMm * unit}`;
      }
    }
    grid.innerHTML = `<svg width="100%" height="100%" stroke="#416594" fill="none"><path d="${paths[0]}" stroke-opacity=".10"/><path d="${paths[1]}" stroke-opacity=".19"/></svg>`;
  }

  function ticks(el, origin, length, mm, unit) {
    const horizontal = el === rx;
    const base = 10 ** Math.floor(Math.log10(36 / unit));
    const major = [1, 2, 5, 10].find((n) => n * base * unit >= 36) * base;
    const count = major * unit >= 42 ? 10 : 5;
    const spacing = (major * unit) / count;
    let marks = '',
      labels = '';
    for (let i = Math.ceil(-origin / spacing); i <= (length - origin) / spacing; i++) {
      const p = origin + i * spacing;
      const line = i % count === 0 ? 10 : (2 * i) % count === 0 ? 7 : 4;
      marks += horizontal ? `M${p} ${size}v-${line}` : `M${size} ${p}h-${line}`;
      if (i % count !== 0) continue;
      const label = G.round((i * major) / count);
      const at = horizontal ? `x="${p}" y="11"` : `transform="translate(11 ${p}) rotate(-90)"`;
      labels += `<text ${at} data-mm="${label}" opacity="${label < 0 || label > mm ? 0.55 : 1}">${label}</text>`;
    }
    el.querySelector('svg').innerHTML =
      `<path d="${marks}" stroke="currentColor" opacity=".65" fill="none" />${labels}`;
  }
  function highlight(bounds, unit) {
    extent = bounds;
    if (rx.hidden) return;
    const x = rx.querySelector('i'),
      y = ry.querySelector('i');
    x.hidden = y.hidden = !bounds;
    if (!bounds) return;
    x.style.left = originX + bounds.x * unit + 'px';
    x.style.width = bounds.w * unit + 'px';
    y.style.top = originY + bounds.y * unit + 'px';
    y.style.height = bounds.h * unit + 'px';
  }
  function render(prefs, b, unit) {
    grid.hidden = !prefs.visible;
    if (prefs.visible) paintGrid(b, unit, prefs.step);
    rx.hidden = ry.hidden = corner.hidden = !prefs.rulers;
    if (!prefs.rulers) return;
    const r = board.getBoundingClientRect(),
      x = rx.getBoundingClientRect(),
      y = ry.getBoundingClientRect();
    originX = r.left - x.left;
    originY = r.top - y.top;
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
    x.style.left = e.clientX - r.left - size + 'px';
    y.style.top = e.clientY - r.top - size + 'px';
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
