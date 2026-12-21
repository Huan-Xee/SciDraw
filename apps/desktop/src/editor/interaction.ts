import { isLanguage, isWindows, locale, tr, th } from '../i18n.ts';
import { actionFor, names, titleWithKey } from '../shortcuts';
import { applyTheme, initialPreferences, type AppPreferences } from '../preferences';
import { openSettings, refreshSettings } from './settings';
import type { GridPreferences, Panels, ShapePreferences, SnapshotEvent } from '../editor';
import type { EditGesture, EditorSnapshot, Point, Port } from './model';
import { $, desk, board, canvas, menu, dlg, esc, fmt, icon, iconPaths, button } from './elements';
import { graphics, updatePhotos, type DragPatch } from './graphics';
import { review } from './review';
import { createScene } from './scene';
import { SciArrange } from './arrange';
import { SciEquations } from './equations';
import { createStudio } from './studio';
import { agents, checks, copyDrawingGuide, plugins, validation, updateExportOptions } from './dialogs';
import { library, inspector, stripMarkup } from './inspector';
import {
  view,
  state,
  installSnapshot,
  dialogType,
  post,
  current,
  paper,
  pointer,
  pointerSpace,
  tip,
  show,
  cancel,
  edit,
  find,
  chosen,
} from './session';
import { GridView } from './grid-view';
import { RulerGuides, Sheets, pageLabel } from './workspace';
import { Palette, lib, cardLabel } from './palette';
import { createSketch } from './sketch';
import { createVertexEditor } from './vertices';
import { createSampler } from './sampler';
import { createQuick } from './quick';

function canvasLabels() {
  const labels = {
    preview: tr('图稿预览'),
    edge: tr('端口连线'),
    connect: tr('可连接'),
    mismatch: tr('方向不匹配'),
  };
  graphics('art.labels', labels);
  // Leave paths, artwork text and the live route cache in place.
  for (const edge of canvas.querySelectorAll('.edge')) edge.setAttribute('aria-label', labels.edge);
  for (const port of canvas.querySelectorAll<SVGElement>('[data-port]')) {
    const title = port.querySelector('title');
    const label = port.dataset.ok === 'true' ? labels.connect : labels.mismatch;
    if (title) title.textContent = `${port.dataset.port} · ${label}`;
  }
}
canvasLabels();

const desktopUI = window.scidrawUI;
const sampler = createSampler(() => quick.refresh());
const vertices = createVertexEditor();
const sketch = createSketch({ clear: clearGuides, guides: showGuides, grid: markGrid, insert });
const SciStudio = createStudio(setTool);
const quick = createQuick(
  command,
  () => sketch.active() || vertices.active() || sampler.active() || !!view.hoverTile,
);
const select = (ids: string[]) => post('select', { ids: SciArrange.expand(current(), ids) });
let from: Port | null = null;
let pan: Point = [0, 0];
let autofit = true;
let heldLeft = false,
  heldRight = false;

function frame({ statusOnly = false } = {}) {
  desktopUI.project(
    state,
    { tool: view.tool, slot: view.slot, panel: view.panel },
    graphics('view.percent', view.unit),
    iconPaths,
  );
  if (!statusOnly) GridView.controls(state.gridPrefs);
}
const scene = createScene(
  canvas,
  (...args) => graphics('art.draw', ...args),
  (...args) => graphics('art.selection', ...args),
  GridView.highlight,
);

interface DragLayer {
  gesture: EditGesture;
  nodes: Map<string, SVGElement>;
  links: Map<string, SVGElement>;
  grips: Element;
  handles?: string;
}
let dragLayer: DragLayer | null = null;
let paintedSelection: string[] = [];
const measure = document.createElement('div');
measure.id = 'transform-measure';
measure.hidden = true;
measure.setAttribute('aria-hidden', 'true');
measure.innerHTML = '<span></span>' + icon('lock', 12);
const measurement = measure.querySelector('span')!;
document.body.append(measure);

function finishPreview() {
  measure.hidden = true;
  if (!dragLayer) return;
  dragLayer = null;
  graphics('gesture.finish');
}

function draw(doc = current()) {
  const { widthMm: width, heightMm: height } = doc.boards[0];
  const temporary = doc !== current();
  if (temporary) scene.invalidate();
  finishPreview();
  paintedSelection = state.selected;
  const viewBox = [0, 0, width, height].join(' ');
  if (canvas.getAttribute('viewBox') !== viewBox) {
    canvas.setAttribute('viewBox', viewBox);
    $('#caption').innerHTML = '<span class="ellipsis"></span><span>' + width + ' × ' + height + ' mm</span>';
  }
  $('#caption').firstElementChild!.textContent = pageLabel();
  canvas.setAttribute('aria-label', pageLabel());
  scene.render(doc, state.activePage, state.selected, view.unit, view.tool === 'connect', from);
  if (temporary) scene.invalidate();
  else {
    vertices.refresh();
    sampler.refresh();
    quick.refresh();
  }
}

function setAppPrefs(prefs: AppPreferences) {
  state.appPrefs = prefs;
  frame({ statusOnly: true });
  quick.refresh();
  applyTheme(prefs.theme);
  refreshSettings();
}

function setSnapping(on: boolean) {
  state.snapEnabled = on;
  refreshSettings();
  const control = $('[data-action="snap"]');
  control?.setAttribute('aria-checked', String(on));
  refreshPreview();
}

function gridStep(bypass?: boolean) {
  return state.gridPrefs.snap && !bypass ? state.gridPrefs.step : 0;
}

function refreshPreview() {
  if (view.drag?.mode === 'sketch' && view.drag.moved) sketch.preview(view.drag);
  if (view.drag && 'raw' in view.drag && view.drag.raw) previewDrag(view.drag);
  if (view.hoverTile && placementPointer) previewTile();
}

function setGridPrefs(prefs: GridPreferences) {
  const reflow = prefs.rulers !== state.gridPrefs.rulers;
  state.gridPrefs = prefs;
  refreshSettings();
  GridView.controls(prefs);
  if (reflow && autofit) fit();
  else position();
  refreshPreview();
}

function markGrid(axes?: string[], x?: number, y?: number, bypass = false) {
  $('[data-action="gridSnap"]').classList.toggle('bypassed', state.gridPrefs.snap && bypass);
  if (axes?.length) canvas.insertAdjacentHTML('beforeend', graphics('overlay.grid', axes, view.unit, x, y));
}
function clearGuides() {
  $('#grid-marker')?.remove();
  $('[data-action="gridSnap"]')?.classList.remove('bypassed');
  $('#snap-guides')?.remove();
  $('#placement')?.remove();
  $('#sketch-ghost')?.remove();
  $('[data-action="snap"]')?.classList.remove('bypassed');
}

function showGuides(guides: unknown[], bypass = false) {
  $('#snap-guides')?.remove();
  $('[data-action="snap"]').classList.toggle('bypassed', state.snapEnabled && bypass);
  if (guides.length)
    canvas.insertAdjacentHTML('beforeend', graphics('overlay.guides', guides, view.unit, paper()));
}
function tilePosition(type: string, xy: Point, bypass: boolean) {
  const c = lib(type);
  if (!c) return;
  return graphics(
    'gesture.tile',
    RulerGuides.snapDoc(),
    c,
    c.kind === 'template' ? state.catalog : [],
    xy,
    view.unit,
    state.snapEnabled && !bypass,
    gridStep(bypass),
  );
}
let placementPointer: { xy: Point; option: boolean } | null = null;
function previewTile() {
  if (!placementPointer || !view.hoverTile) return;
  clearGuides();
  const { xy, option } = placementPointer;
  const result = tilePosition(view.hoverTile, xy, option);
  if (!result) return;
  const { x, y, guides } = result;
  canvas.insertAdjacentHTML('beforeend', graphics('overlay.placement', result, view.unit));
  showGuides(guides, option);
  markGrid(result.gridAxes, x, y, option);
}
function endTile() {
  placementPointer = null;
  view.hoverTile = null;
  clearGuides();
}

function optionChange(e: KeyboardEvent) {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.key === 'Shift' && sketch.active() && !view.drag) sketch.describe(e.type === 'keydown');
  if (e.key === 'Shift' && view.drag && 'shift' in view.drag) {
    view.drag.shift = e.type === 'keydown';
    refreshPreview();
  }
  if (e.key !== 'Alt') return;
  const option = e.type === 'keydown';
  if (view.drag?.mode === 'sketch') {
    view.drag.option = option;
    return refreshPreview();
  }
  if (view.drag && 'raw' in view.drag && view.drag.raw && option !== view.drag.option) {
    view.drag.option = option;
    previewDrag(view.drag);
  }
  if (view.hoverTile && placementPointer && option !== placementPointer.option) {
    placementPointer.option = option;
    previewTile();
  }
}
document.addEventListener('keydown', optionChange);
document.addEventListener('keyup', optionChange);

const inset = () => (state.gridPrefs.rulers ? GridView.size : 0);
function position() {
  const p = graphics('view.position', paper(), view.unit, desk.clientWidth, desk.clientHeight, inset(), pan);
  for (const [key, value] of Object.entries(p)) board.style.setProperty(key, value + 'px');
  GridView.render(state.gridPrefs, paper(), view.unit);
  RulerGuides.render();
  quick.refresh();
  desktopUI.zoom(graphics('view.percent', view.unit));
}
function fit() {
  if (!state) return;
  view.unit = graphics('view.fit', paper(), desk.clientWidth, desk.clientHeight, inset());
  pan = [0, 0];
  autofit = true;
  position();
  draw();
}
function zoom(z: number | string, x?: number, y?: number) {
  const r = desk.getBoundingClientRect();
  [view.unit, pan] = graphics(
    'view.zoom',
    view.unit,
    z,
    pan,
    x,
    y,
    inset(),
    r.left,
    r.top,
    r.width,
    r.height,
  );
  autofit = false;
  position();
  draw();
}
function setTool(k: Panels['tool'], redraw = true) {
  sketch.stop();
  vertices.stop();
  sampler.stop();
  if (k !== 'brush') SciStudio?.stop();
  view.tool = k;
  from = null;
  desk.classList.toggle('brush-tool', k === 'brush');
  desk.classList.toggle('hand', k === 'hand' || view.space);
  desk.classList.toggle('connect', k === 'connect');
  $('#hint').hidden = k !== 'connect';
  $('#hint').textContent = tr('点选蓝色输出端口，再选择输入端口 · Esc 退出');
  if (!redraw) return;
  frame();
  draw();
}
function insert(type: string, xy?: Point, bypass = false) {
  const c = lib(type);
  if (!c) return;
  if (xy) {
    const location = tilePosition(type, xy, bypass);
    if (location)
      edit(
        [{ op: c.kind === 'template' ? 'template.insert' : 'node.create', type, atMm: location.atMm }],
        tr('拖入{0}', cardLabel(c)),
      );
    return;
  }
  if (c.kind === 'template') {
    const atMm =
      c.definition?.format === 'scidraw.fragment' ? graphics('gesture.insert', current(), c) : [0, 0];
    edit([{ op: 'template.insert', type, atMm }], '插入模板');
    return;
  }
  const atMm = graphics('gesture.insert', current(), c);
  edit([{ op: 'node.create', type, atMm }], tr('插入{0}', cardLabel(c)));
}
function changeField(el: HTMLInputElement) {
  const k = el.dataset.field;
  if (!k || !state) return;
  const n = chosen()[0],
    id = n?.id,
    v = el.type === 'number' ? el.valueAsNumber : el.value;
  if (el.type === 'number' && !Number.isFinite(v)) {
    inspector();
    draw();
    tip(tr('请填写有效的数字'), true);
    return;
  }
  let op;
  if (['widthMm', 'heightMm'].includes(k)) op = { op: 'board.setSize', patch: { [k]: v } };
  else if (!n) return;
  else if (n.from) {
    const points = structuredClone(n.points);
    const target = points[+k.slice(1)];
    if (!target || typeof v !== 'number') return;
    target[k[0] === 'x' ? 0 : 1] = v;
    op = { op: 'edge.setWaypoints', id, points };
  } else if (['x', 'y'].includes(k))
    op = { op: 'node.move', id, atMm: [k === 'x' ? v : n.frameMm.x, k === 'y' ? v : n.frameMm.y] };
  else if (['w', 'h'].includes(k))
    op = { op: 'node.resize', id, patch: graphics('gesture.dimension', n, k, v) };
  else if (k === 'size') op = { op: 'style.patch', id, patch: { size: v } };
  else op = { op: 'node.setParams', id, patch: { [k]: v } };
  edit([op], ['count', 'highlight'].includes(k) ? tr('调整采样区间') : tr('修改属性'));
}
document.addEventListener('change', (e) => {
  if (!(e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement)) return;
  if (e.target.matches('.agent-mode')) {
    const area = e.target.closest('.card')!;
    const write = area.querySelector<HTMLElement>('.agent-write')!;
    write.hidden = e.target.value !== 'apply';
    area.querySelector<HTMLElement>('.agent-note')!.hidden = !write.hidden;
    if (write.hidden) write.querySelectorAll('input').forEach((input) => (input.checked = false));
    return;
  }
  if (e.target.id === 'rulers-visible') post('gridPrefs', { rulers: (e.target as HTMLInputElement).checked });
  else if (e.target.id === 'grid-visible')
    post('gridPrefs', { visible: (e.target as HTMLInputElement).checked });
  else if (e.target.id === 'grid-step') post('gridPrefs', { step: Number(e.target.value) });
  else if (e.target.hasAttribute('data-aspect-lock'))
    edit(
      [
        {
          op: 'node.transform',
          id: state.selected[0],
          patch: { lockAspect: (e.target as HTMLInputElement).checked },
        },
      ],
      tr('锁定宽高比'),
    );
  else if (e.target.dataset.lock)
    edit(
      [
        {
          op: 'lock.patch',
          id: state.selected[0],
          patch: { [e.target.dataset.lock]: (e.target as HTMLInputElement).checked },
        },
      ],
      '修改位置锁',
    );
  else if (e.target.id === 'format' || e.target.id === 'ppi') updateExportOptions();
  else if (e.target.dataset.field === 'labelLocale' && isLanguage(e.target.value)) {
    const n = chosen()[0];
    if (n?.type === 'core.strip') {
      edit(
        [{ op: 'node.setParams', id: n.id, patch: { labelLocale: e.target.value } }],
        '更改采样带标注语言',
      );
    }
  } else if (e.target instanceof HTMLInputElement) changeField(e.target);
});
document.addEventListener('input', (e) => {
  const t = e.target;
  if (t instanceof HTMLInputElement && (t.dataset.field === 'highlight' || t.dataset.field === 'count')) {
    const count = $<HTMLInputElement>('[data-field="count"]').valueAsNumber,
      highlight = $<HTMLInputElement>('[data-field="highlight"]').valueAsNumber;
    const doc = structuredClone(current()),
      n = doc.nodes.find((n) => n.id === state.selected[0]);
    if (!n) return;
    const preview = graphics('art.strip', n, lib(n.type), { ...n.params, count, highlight });
    $('#normal').textContent = String(preview?.normal ?? '—');
    if (preview) {
      $('.stripmini').innerHTML = stripMarkup(preview.colors);
      Object.assign(n, preview.node);
      draw(doc);
    } else {
      // Clear stale, uncommitted previews on blank or out-of-range input.
      const original = graphics('art.strip', chosen()[0]!);
      $('.stripmini').innerHTML = original ? stripMarkup(original.colors) : '';
      draw();
    }
  }
});
document.addEventListener('dragstart', (e) => {
  if (!(e.target instanceof Element)) return;
  const tile = e.target.closest<HTMLElement>('[data-tile]');
  if (tile?.dataset.tile && e.dataTransfer) {
    sketch.stop();
    view.hoverTile = tile.dataset.tile;
    e.dataTransfer.setData('text/plain', view.hoverTile);
    e.dataTransfer.effectAllowed = 'copy';
  }
});
document.addEventListener('dragend', endTile);
desk.addEventListener('dragleave', (e) => {
  if (view.hoverTile && !(e.relatedTarget instanceof Node && desk.contains(e.relatedTarget))) {
    placementPointer = null;
    clearGuides();
  }
});
desk.addEventListener('dragover', (e) => {
  if (view.hoverTile) {
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    placementPointer = { xy: pointer(e), option: e.altKey };
    previewTile();
  }
});
desk.addEventListener('drop', (e) => {
  e.preventDefault();
  if (view.hoverTile) {
    insert(view.hoverTile, pointer(e), e.altKey);
    endTile();
  }
});
document.addEventListener('pointerdown', (e) => {
  if (!(e.target instanceof Element)) return;
  if (!menu.contains(e.target)) menu.hidden = true;
  const parent = e.target.closest('.resize')?.parentElement;
  if (parent) view.drag = { mode: 'panel', client: e.clientX, width: parent.offsetWidth, side: parent.id };
});
desk.addEventListener('pointerdown', (e) => {
  if (
    !(e.target instanceof Element) ||
    e.button !== 0 ||
    e.ctrlKey ||
    !state ||
    e.target.closest('.ruler,#ruler-corner')
  )
    return;
  if (e.target.closest('#vertex-panel,#quickbar')) return;
  desk.focus();
  menu.hidden = true;
  const obj = e.target.closest<SVGElement>('[data-id]'),
    key = obj?.dataset.id,
    n = find(key),
    start = pointer(e);
  if (sampler.down(e)) return;
  if (vertices.down(e, start)) {
    if (view.drag?.mode === 'vertex') post('busy', { id: view.drag.key });
    return;
  }
  if (sketch.start(e, start)) return;
  if (view.tool === 'brush' && !view.space) {
    e.preventDefault();
    SciStudio.paint(key, e.shiftKey);
    return;
  }
  if (view.tool === 'connect' && !view.space) {
    if (!key || !obj?.dataset.port || obj.dataset.ok !== 'true') {
      tip(tr('请选择方向匹配的蓝色端口'));
      return;
    }
    const ref: Port = [key, obj.dataset.port];
    if (!from) {
      from = ref;
      draw();
      $('#hint').textContent = tr('选择蓝色输入端口 · Esc 退出');
    } else {
      edit([{ op: 'edge.connect', from, to: ref }], '连接端口');
      setTool('pointer');
    }
    return;
  }
  const base = { start, px: [e.clientX, e.clientY] as Point, revision: current().revision };
  if (view.space || view.tool === 'hand') {
    view.drag = { ...base, mode: 'pan', pan: [...pan] };
    desk.classList.add('dragging');
    return;
  }
  if (!n || !key || !obj) {
    view.drag = { ...base, mode: 'box', add: e.shiftKey };
    return;
  }
  const ids = SciArrange.expand(current(), state.selected.includes(key) ? state.selected : [key]);
  if (
    e.shiftKey &&
    !obj.dataset.resize &&
    !obj.hasAttribute('data-rotate') &&
    !obj.hasAttribute('data-skew') &&
    !obj.hasAttribute('data-vertex')
  ) {
    select(SciArrange.toggle(current(), state.selected, key));
    return;
  }
  if (!state.selected.includes(key) || ids.length !== state.selected.length) select(ids);
  view.panel = 'props';
  if (n.locked || n.locks?.position) return;
  const groups = current().groups;
  if (groups?.length) {
    const grouped = new Set(groups.flatMap((g) => g.members));
    const selected = new Set(ids);
    if (current().nodes.some((o) => selected.has(o.id) && grouped.has(o.id) && o.locks?.position))
      return tip(tr('编组中有固定对象，请先解锁'), true);
  }
  view.drag = {
    ...base,
    mode: n.from
      ? 'edge'
      : ids.length !== 1
        ? 'move'
        : obj.hasAttribute('data-rotate')
          ? 'rotate'
          : obj.hasAttribute('data-skew')
            ? 'skew'
            : obj.dataset.resize
              ? 'resize'
              : 'move',
    shift: e.shiftKey,
    key,
    ids,
    point: obj.dataset.point,
    corner: obj.dataset.resize,
  };
  post('busy', { id: key });
});

window.addEventListener('pointermove', (e) => {
  sampler.move(e);
  sketch.move(e);
  if (!view.drag) return;
  const t = view.drag;
  if (t.mode === 'panel') {
    const w = t.width + (e.clientX - t.client) * (t.side === 'left' ? 1 : -1);
    document.documentElement.style.setProperty(
      '--' + t.side,
      Math.max(t.side === 'left' ? 195 : 244, Math.min(w, 360)) + 'px',
    );
    return;
  }
  const space = pointerSpace();
  const { ux, uy, dx, dy, started } = graphics(
    'view.drag',
    e.clientX,
    e.clientY,
    t.px[0],
    t.px[1],
    space.unit,
  );
  if (!t.moved && !started) return;
  if (!t.moved) quick.refresh();
  t.moved = true;
  if (t.mode === 'pan') {
    pan = graphics('view.pan', t.pan, ux, uy);
    autofit = false;
    position();
    return;
  }
  const end = pointer(e, space);
  if (t.mode === 'sketch') {
    t.end = end;
    t.option = e.altKey;
    t.shift = e.shiftKey;
    return sketch.preview(t);
  }
  if (t.mode === 'box') {
    const box = graphics('gesture.marquee', current(), t.start, end, dx, dy);
    $('#marquee')?.remove();
    canvas.insertAdjacentHTML('beforeend', graphics('overlay.box', box, view.unit));
    t.box = box.ids;
    return;
  }
  if (t.mode === 'resize' || t.mode === 'rotate' || t.mode === 'skew') {
    const left = e.clientX > innerWidth - 185;
    const top = e.clientY > innerHeight - 55;
    measure.style.transform = `translate3d(${e.clientX + (left ? -16 : 16)}px,${e.clientY + (top ? -14 : 14)}px,0) translate(${left ? '-100%' : '0'},${top ? '-100%' : '0'})`;
  }
  t.raw = { dx, dy, end };
  t.shift = e.shiftKey;
  t.option = e.altKey;
  previewDrag(t);
});

// Look up the stable SVG groups once per gesture. Moving a complex stencil only
// changes its transform. Resizing or rerouting replaces that object's children.
function paintDrag({ moved, resized, edges, handles, bounds }: DragPatch) {
  if (!dragLayer) return;
  const { nodes, links, grips } = dragLayer;
  for (const [id, x, y] of moved) {
    const el = nodes.get(id)!;
    if (x === 0 && y === 0) el.removeAttribute('transform');
    else {
      const shift = `translate(${x} ${y})`;
      if (el.getAttribute('transform') !== shift) el.setAttribute('transform', shift);
    }
  }
  for (const [id, markup] of resized) nodes.get(id)!.innerHTML = markup;
  for (const [id, markup] of edges) links.get(id)!.innerHTML = markup;
  if (handles !== dragLayer.handles) {
    grips.innerHTML = handles;
    dragLayer.handles = handles;
  }
  GridView.highlight(bounds, view.unit);
}

function previewDrag(t: EditGesture) {
  const { mode, key, ids, point, corner, raw } = t;
  if (t.revision !== current().revision) {
    t.ops = [];
    clearGuides();
    draw();
    return;
  }
  const first = dragLayer?.gesture !== t;
  if (first) {
    scene.invalidate();
    const nodes = new Map();
    const links = new Map();
    const root = canvas.firstElementChild!;
    for (const el of root.children) {
      if (!(el instanceof SVGElement)) continue;
      if (el.dataset.id) nodes.set(el.dataset.id, el);
      if (el.dataset.connector) links.set(el.dataset.connector, el);
    }
    dragLayer = { gesture: t, nodes, links, grips: root.lastElementChild! };
  }
  const preview = graphics(
    'gesture.patch',
    first ? RulerGuides.snapDoc() : null,
    {
      mode,
      key,
      ids,
      point,
      corner,
      raw,
      start: t.start,
      shift: t.shift,
      index: t.index,
      control: t.control,
    },
    view.unit,
    state.snapEnabled && !t.option,
    gridStep(t.option),
    state.selected,
    view.tool === 'connect',
    from,
    first ? paintedSelection : null,
  );
  if (!preview) {
    measure.hidden = true;
    return;
  }
  t.ops = preview.ops;
  clearGuides();
  if (!preview.artwork) return;
  paintDrag(preview.artwork);
  if (preview.size || preview.angle !== undefined) {
    measurement.textContent = preview.size
      ? preview.size.map(fmt).join(' × ') + ' mm'
      : fmt(preview.angle!) + '°';
    measure.dataset.locked = String(!!preview.locked);
    measure.hidden = false;
  }
  if (preview.vertices) vertices.paint(preview.vertices);
  if (mode === 'move') showGuides(preview.guides, t.option);
  markGrid(preview.gridAxes, preview.point?.[0], preview.point?.[1], t.option);
}

function drop(cancel = false) {
  if (!view.drag) return;
  const t = view.drag;
  view.drag = null;
  quick.refresh();
  finishPreview();
  clearGuides();
  desk.classList.remove('dragging');
  $('#marquee')?.remove();
  if (t.mode === 'sketch') return sketch.finish(t, cancel);
  if (t.mode === 'box' && !cancel) select([...new Set([...(t.add ? state.selected : []), ...(t.box || [])])]);
  if ('key' in t) {
    if (!cancel && t.ops?.length)
      post('edit', {
        revision: t.revision,
        ops: t.mode === 'move' ? SciArrange.move(current(), t.ids, t.ops) : t.ops,
        label:
          t.mode === 'edge'
            ? tr('调整连线折点')
            : t.mode === 'resize'
              ? tr('调整尺寸')
              : t.mode === 'rotate'
                ? tr('旋转')
                : t.mode === 'skew'
                  ? tr('倾斜')
                  : t.mode === 'vertex'
                    ? tr('编辑顶点')
                    : tr('移动对象'),
      });
    else draw();
    post('busy', { id: null });
  }
}
window.addEventListener('pointerup', (e) => {
  if (view.tool === 'connect' && from) {
    const end = document.elementFromPoint(e.clientX, e.clientY)?.closest<SVGElement>('[data-port]');
    if (end?.dataset.ok === 'true' && end.dataset.id !== from[0]) {
      edit([{ op: 'edge.connect', from, to: [end.dataset.id, end.dataset.port] }], '连接端口');
      setTool('pointer');
    }
  }
  drop();
});
window.addEventListener('pointercancel', () => drop(true));
window.addEventListener('blur', () => {
  drop(true);
  endTile();
  view.space = false;
  desk.classList.toggle('hand', view.tool === 'hand');
});
desk.addEventListener(
  'wheel',
  (e) => {
    e.preventDefault();
    if (e.ctrlKey || e.metaKey) zoom(graphics('view.wheel', view.unit, e.deltaY), e.clientX, e.clientY);
    else {
      pan = graphics('view.pan', pan, -e.deltaX, -e.deltaY);
      autofit = false;
      position();
    }
  },
  { passive: false },
);
let startUnit = view.unit;
desk.addEventListener('gesturestart', (e) => {
  e.preventDefault();
  startUnit = view.unit;
});
desk.addEventListener('gesturechange', (e) => {
  e.preventDefault();
  zoom(
    graphics('view.pinch', startUnit, (e as MouseEvent & { scale: number }).scale),
    (e as MouseEvent).clientX,
    (e as MouseEvent).clientY,
  );
});
desk.addEventListener('dblclick', (e) => {
  if (!(e.target instanceof Element) || vertices.active() || e.target.closest('#quickbar')) return;
  const k = e.target.closest<SVGElement>('[data-id]')?.dataset.id;
  if (k && SciArrange.isGrouped(current(), k)) {
    focusMember = k;
    post('select', { ids: [k] });
  } else if (k && find(k)?.type === 'core.math') SciEquations.open(find(k));
  else if (k && find(k)?.type === 'core.photo') SciStudio.run('editPhoto');
  else if (k && find(k)?.type === 'core.chart') SciStudio.run('editChart');
  else if (k) focusInspector();
});
let focusMember: string | null = null;
function focusInspector() {
  view.panel = 'props';
  heldRight = true;
  $('#right').hidden = false;
  frame();
  inspector();
  const t = $<HTMLInputElement>('#right [data-field]');
  if (t) {
    t.focus();
    t.select();
  }
}
function smallScreen() {
  if (!heldLeft) $('#left').hidden = innerWidth < 1170;
  if (!heldRight) $('#right').hidden = innerWidth <= 1000;
}
window.addEventListener('resize', smallScreen);
new ResizeObserver(() => {
  if (state) {
    if (autofit) fit();
    else position();
  }
}).observe(desk);

function refreshLanguage() {
  // The editor keeps the document, canvas, view transform and undo stack.
  // Refresh only UI projections that can contain labels in the old language.
  frame();
  canvasLabels();
  Palette.refreshLanguage();
  library();
  inspector();
  $('#hint').textContent = tr('点选蓝色输出端口，再选择输入端口 · Esc 退出');
  $('#caption').firstElementChild!.textContent = pageLabel();
  canvas.setAttribute('aria-label', pageLabel());
  RulerGuides.render();
  refreshSettings();
  $('#toast').hidden = true;
}

function command(k: string, el?: HTMLElement) {
  if (document.querySelector('#update-dialog[open]')) return;
  quick.hide();
  quick.refresh();
  if (!['snap', 'gridSnap', 'plus', 'minus', 'fit'].includes(k)) sketch.stop();
  if (k === 'sampler') {
    if (sampler.active()) sampler.stop();
    else {
      setTool('pointer');
      void sampler.start();
    }
    return;
  }
  if (!['plus', 'minus', 'fit'].includes(k)) sampler.stop();
  if (!dlg.open && vertices.run(k)) return;
  if (k === 'vertices') {
    if (vertices.active()) vertices.stop();
    else {
      setTool('pointer');
      vertices.begin();
    }
    return;
  }
  if (!['undo', 'redo', 'snap', 'gridSnap', 'plus', 'minus', 'fit'].includes(k)) vertices.stop();
  if (k === 'settings') {
    if (dlg.open && dialogType === 'settings') return;
    if (dlg.open || view.drag || view.hoverTile) return tip(tr('请先完成当前操作再打开设置。'));
    if (document.activeElement instanceof HTMLInputElement) document.activeElement.blur();
    menu.hidden = true;
    GridView.close();
    openSettings();
    return;
  }
  if (k.startsWith('language.')) {
    const language = k.slice('language.'.length);
    if (!isLanguage(language) || (language === locale() && !state.appPrefs.automaticLanguage)) return;
    if ((dlg.open && dialogType !== 'settings') || view.drag || view.hoverTile)
      return tip(tr('请先完成当前操作再切换语言。'));
    const control = document.activeElement;
    if (control instanceof HTMLInputElement && control.matches('[data-field]')) control.blur();
    menu.hidden = true;
    post('language', { language });
    return;
  }
  // Keep native menu accelerators from editing the document behind the preferences page.
  if (dlg.open && dialogType === 'settings' && k !== 'close') return;
  const ns = chosen(),
    n = ns[0],
    id = n?.id,
    prop = el?.dataset || {};
  if (k !== 'file') menu.hidden = true;
  if (view.tool === 'brush' && k !== 'brush' && k !== 'close') setTool('pointer');
  if (quick.run(k)) return;
  if (SciStudio?.run(k)) return;
  if (k === 'pages' || k.startsWith('page')) return Sheets.run(k, el);
  if (k.startsWith('guide')) return RulerGuides.run(k);
  if (k === 'arrange') return SciArrange.open();
  if (k === 'autoLayout') return SciArrange.run('auto');
  if (
    ['group', 'ungroup'].includes(k) ||
    (['duplicate', 'delete'].includes(k) &&
      ns.length > 1 &&
      ns.some((o) => SciArrange.isGrouped(current(), o.id)))
  )
    return SciArrange.run(k);
  if (
    ['save', 'saveAs', 'fork', 'open', 'export', 'check', 'new'].includes(k) &&
    document.activeElement instanceof HTMLElement &&
    document.activeElement.dataset.field
  )
    document.activeElement.blur();
  switch (k) {
    case 'shapeGroup':
      Palette.browse(prop.group);
      break;
    case 'clearFilter':
      Palette.browse();
      break;
    case 'favorites':
    case 'recent':
      Palette.toggle(k);
      break;
    case 'libPrev':
    case 'libNext':
      Palette.step(k === 'libNext' ? 1 : -1);
      break;
    case 'favorite':
      post('favorite', { type: prop.favorite });
      break;
    case 'shapeNotices':
      show(
        'shapeNotices',
        tr('图形来源'),
        `<p>${th('部分矢量图形由 draw.io 32.7.4 图形库转换，版权归原作者。许可及来源见应用包 Contents/Resources/ShapeNotices.txt。')}</p>`,
        button('close', tr('知道了'), '', 'primary'),
      );
      break;
    case 'gridSnap':
      post('gridPrefs', { snap: !state.gridPrefs.snap });
      break;
    case 'gridSettings':
    case 'gridCorner':
      GridView.toggle(el);
      break;
    case 'snap': {
      const enabled = !state.snapEnabled;
      setSnapping(enabled);
      post('snap', { enabled });
      break;
    }
    case 'file':
      menu.hidden = false;
      break;
    case 'left':
    case 'right': {
      if (k === 'left') heldLeft = true;
      else heldRight = true;
      const side = $('#' + k);
      side.hidden = !side.hidden;
      if (innerWidth <= 1000 && !side.hidden) $(k === 'left' ? '#right' : '#left').hidden = true;
      break;
    }
    case 'library':
    case 'layers':
      view.slot = k;
      frame();
      library();
      break;
    case 'props':
    case 'history':
      view.panel = k;
      frame();
      inspector();
      break;
    case 'find':
      view.slot = 'library';
      $('#left').hidden = false;
      frame();
      library();
      Palette.browse();
      $<HTMLInputElement>('#query').focus();
      break;
    case 'new':
      show(
        'new',
        tr('新建图稿'),
        `<label>${th('工程名称')}<input id="newTitle" maxlength="100" value="${th('未命名图稿')}"></label><div class="twocol"><label>${th('宽度 · mm')}<input type="number" step=".1" id="newWidth" value="${state.appPrefs.widthMm}"></label><label>${th('高度 · mm')}<input type="number" step=".1" id="newHeight" value="${state.appPrefs.heightMm}"></label></div><div class="row">${([85, 156, 170] as const).map((w) => button('preset', { 85: tr('单栏 '), 156: tr('中文稿 '), 170: tr('双栏 ') }[w] + w + ' mm', '', 'secondary', '', `data-width="${w}"`)).join('')}</div>`,
        button('sample', tr('打开采样示例')) + button('create', tr('新建空白画板'), 'new', 'primary'),
      );
      break;
    case 'preset':
      $<HTMLInputElement>('#newWidth').value = prop.width ?? '';
      break;
    case 'create':
    case 'sample':
      post(
        'new',
        k === 'sample'
          ? { demo: true }
          : {
              title: $<HTMLInputElement>('#newTitle').value.trim(),
              width: $<HTMLInputElement>('#newWidth').valueAsNumber,
              height: $<HTMLInputElement>('#newHeight').valueAsNumber,
            },
      );
      break;
    case 'rename':
    case 'renameNode':
      show(
        k,
        tr('修改名称'),
        `<input id="name" maxlength="100" value="${esc(k === 'rename' ? current().title : n?.name)}">`,
        cancel() + button('name', tr('确定'), '', 'primary'),
      );
      $<HTMLInputElement>('#name').select();
      break;
    case 'name': {
      const v = $<HTMLInputElement>('#name').value.trim();
      if (!v) return tip(tr('请输入名称'), true);
      edit(
        [dialogType === 'rename' ? { op: 'document.rename', title: v } : { op: 'node.rename', id, name: v }],
        '修改名称',
      );
      dlg.close();
      break;
    }
    case 'help': {
      const labels = names();
      const keys = (ids: string[]) =>
        ids.map((id) => esc(titleWithKey(state.appPrefs.shortcuts, id, labels[id]!))).join('　');
      show(
        'help',
        tr('绘图入门'),
        `<p>${th('单击组件后在画布按住拖动绘制，或单击放置。双击组件可直接插入。按住 Shift 临时切换宽高比锁定，Esc 取消。双击画布对象编辑属性。')}</p><p>${th('工具栏的“智能对齐”或 ⌘; 可切换吸附。靠近图形边缘、中心或等距位置时出现辅助线和间距。“网格对齐”按选区左上角吸附，点旁边的网格按钮可设置间距或隐藏标尺、网格。两者同时开启时，每个方向优先采用智能对齐。拖动中按住 Option 可暂时自由移动。')}</p><p>${th('从标尺拖出参考线，双击修改位置，拖出画板删除。按住 Shift 多选后点“排列”编组。双击组内对象可编辑单个成员。底部可添加画板，保存包含全部画板，导出仅包含当前画板。')}</p><p>${th('选择连线工具，依次点击输出、输入端口建立连线。拖动已有线段添加折点，选中连线可恢复自动布线。按空格拖动画布。')}</p>
 <div class="note">${keys(['pointer', 'hand', 'shape', 'ellipse', 'text', 'math', 'connect'])}<br>${keys(['group', 'ungroup', 'duplicate', 'repeat'])}<br>${th('⌘K 搜索　⌘Z 撤销　⇧⌘Z 重做')}<br>${th('方向键移动 0.1 mm　按住 Shift 移动 1 mm')}<br>${th('⌘0 适合窗口　⌘S 保存　⇧⌘E 导出')}</div><p>${th('示例使用合成内容。科研组件中的叠片和公式用于绘图示意。')}</p>`,
      );
      break;
    }
    case 'save':
    case 'saveAs':
    case 'fork':
    case 'open':
      post(k);
      break;
    case 'copyDrawingGuide':
      copyDrawingGuide(prop.example);
      break;
    case 'structureSample':
      post('new', { demo: 'structure', documentId: current().documentId });
      break;
    case 'copyPaperPrompt':
      post('copyPaperPrompt', { text: $('#paper-prompt').textContent });
      break;
    case 'copy':
    case 'doctor':
      post(k);
      break;
    case 'redo':
    case 'undo':
      if (document.activeElement?.matches('input, textarea, [contenteditable="true"]')) {
        document.execCommand(k);
        return;
      }
      if (state[k]) post(k);
      break;
    case 'check':
    case 'export':
      post('check', { export: k === 'export' });
      break;
    case 'write':
      if (!validation) return;
      post('export', {
        format: $<HTMLSelectElement>('#format').value,
        ppi: +$<HTMLSelectElement>('#ppi').value,
        revision: validation.revision,
        pageId: validation.pageId,
      });
      break;
    case 'locate':
      dlg.close();
      if (prop.id) select([prop.id]);
      fit();
      break;
    case 'plugins':
      plugins();
      break;
    case 'remove':
      post('remove', { key: prop.key });
      break;
    case 'install':
    case 'demoPack':
    case 'paperDemo':
      post('install', { demo: k !== 'install', paper: k === 'paperDemo' });
      break;
    case 'agent':
      agents();
      break;
    case 'on':
    case 'off':
      post('bridge', { enabled: k === 'on' });
      break;
    case 'allow': {
      const card = el?.closest('.card');
      if (!card) break;
      const mode = card.querySelector('select')?.value || 'read';
      const permissions = Object.fromEntries(
        Array.from(card.querySelectorAll<HTMLInputElement>('input[data-capability]:checked'))
          .filter((input) => mode === 'apply' || input.dataset.capability === 'preview')
          .map((input) => [input.dataset.capability, true]),
      );
      post(k, {
        client: prop.client,
        mode,
        permissions,
        revision: current().revision,
        documentId: current().documentId,
        pageId: state.activePage,
        selectionVersion: state.selectionVersion,
      });
      break;
    }
    case 'deny':
      post(k, { client: prop.client });
      break;
    case 'reviewView':
      review(el);
      break;
    case 'approve':
    case 'reject':
      post('decide', { client: prop.client, requestId: prop.request, accept: k === 'approve' });
      break;
    case 'close':
      dlg.close();
      break;
    case 'pointer':
    case 'connect':
    case 'hand':
      setTool(k);
      break;
    case 'text':
    case 'shape':
    case 'ellipse':
    case 'strip':
    case 'math':
      insert('core.' + k);
      break;
    case 'lockParams':
    case 'lockStyle': {
      if (!n || n.from) return;
      const a = k === 'lockStyle' ? 'style' : 'params';
      edit([{ op: 'lock.patch', id, patch: { [a]: !n.locks[a] } }], '修改对象锁');
      break;
    }
    case 'delete':
      if (n)
        edit(
          ns
            .filter((v): boolean => !!v.from)
            .concat(ns.filter((v) => !v.from))
            .map((v) => ({ op: 'object.delete', id: v.id })),
          '删除对象',
        );
      break;
    case 'duplicate': {
      // Keep embedded images, detached plug-in snapshots and manual
      // waypoints inside the native document engine.
      const ids = ns.filter((item) => !item.from).map((item) => item.id);
      if (ids.length === 1 && SciArrange.isGrouped(current(), ids[0]!)) {
        // A member entered by double click is copied individually.
        const ops = graphics('gesture.duplicate', ns, current().edges);
        if (ops.length) edit(ops, '复制对象');
      } else if (ids.length) edit([{ op: 'group.duplicate', ids }], '复制对象');
      break;
    }
    case 'alignX':
    case 'alignY': {
      const ops = graphics('gesture.align', ns, k);
      if (ops.length) edit(ops, '对齐对象');
      break;
    }
    case 'route':
      edit([{ op: 'edge.setWaypoints', id, points: [] }], '恢复自动布线');
      break;
    case 'bend':
      edit(graphics('gesture.bend', current(), n), '添加折点');
      break;
    case 'fit':
      fit();
      break;
    case 'plus':
    case 'minus':
    case 'actual':
      zoom(k);
      break;
  }
}
const drawingType = (el: HTMLElement) =>
  el.dataset.tile ||
  (el.matches('#bar [data-action="shape"],#bar [data-action="text"],#bar [data-action="math"]')
    ? 'core.' + el.dataset.action
    : '');
document.addEventListener('dblclick', (e) => {
  if (!(e.target instanceof Element)) return;
  const button = e.target.closest<HTMLElement>('[data-tile],#bar [data-action]');
  const type = button && drawingType(button);
  if (!type || !state || dlg.open) return;
  e.preventDefault();
  sketch.stop();
  view.panel = 'props';
  insert(type);
});
document.addEventListener('click', (e) => {
  if (!(e.target instanceof Element)) return;
  const el = e.target.closest<HTMLElement>('[data-action],[data-tile],[data-select],[data-color]');
  if (!el) return;
  const v = el.dataset;
  const type = drawingType(el);
  if (type) {
    if (e.detail > 1 || !state || dlg.open) return;
    view.panel = 'props';
    if (view.tool !== 'pointer' || vertices.active() || sampler.active()) setTool('pointer');
    // Keyboard activation and assistive technology retain instant insertion.
    if (e.detail === 0) {
      sketch.stop();
      insert(type);
    } else sketch.arm(el, type, e);
    quick.refresh();
    return;
  }
  if (v.select) {
    sketch.stop();
    if (e.shiftKey) select(SciArrange.toggle(current(), state.selected, v.select));
    else post('select', { ids: [v.select] });
    return;
  }
  if (v.color && v.key) {
    edit([{ op: 'style.patch', id: state.selected[0], patch: { [v.key]: v.color } }], '更改配色');
    return;
  }
  if (v.action) command(v.action, el);
});
document.addEventListener('keydown', (e) => {
  if (document.querySelector('#update-dialog[open]')) return;
  if (e.isComposing || e.keyCode === 229) return;
  const t = e.target;
  if (!(t instanceof Element)) return;
  if ((e.metaKey || e.ctrlKey) && e.key === ',' && !e.altKey && !e.shiftKey) {
    e.preventDefault();
    if (!e.repeat) command('settings');
    return;
  }
  if (dlg.open && dialogType === 'settings') {
    if (e.key === 'Escape') {
      e.preventDefault();
      if (t instanceof HTMLInputElement) t.blur();
      dlg.close();
    }
    return;
  }
  if (e.key === 'Escape') {
    if (!$('#grid-popover').hidden) {
      GridView.close();
      desk.focus();
      return;
    }
    if (dlg.open) {
      dlg.close();
      return;
    }
    if (t instanceof HTMLInputElement && t.id === 'query' && t.value) {
      e.preventDefault();
      t.value = '';
      t.dispatchEvent(new Event('input', { bubbles: true }));
      return;
    }
    if (t instanceof HTMLInputElement) {
      inspector();
      desk.focus();
      draw();
      return;
    }
    menu.hidden = true;
    drop(true);
    setTool('pointer');
    return;
  }
  if (dlg.open) {
    if (e.key === 'Enter' && t.tagName === 'INPUT')
      dlg.querySelector<HTMLButtonElement>('button.primary')?.click();
    return;
  }
  if (t instanceof HTMLSelectElement || t.closest('textarea,[contenteditable]')) return;
  if (t instanceof HTMLInputElement) {
    if (e.key === 'Enter') t.blur();
    return;
  }
  if (vertices.keyboard(e)) {
    e.preventDefault();
    return;
  }
  if (isWindows && state && e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey && e.key.toLowerCase() === 'y') {
    e.preventDefault();
    if (!e.repeat) command('redo');
    return;
  }
  if (!isWindows && state && e.ctrlKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === 'g') {
    e.preventDefault();
    command(e.shiftKey ? 'ungroup' : 'group');
    return;
  }
  if (state && !view.drag) {
    const action = actionFor(e, state.appPrefs.shortcuts);
    if (action) {
      e.preventDefault();
      if (!e.repeat) command(action);
      return;
    }
  }
  if (e.metaKey || e.altKey || e.ctrlKey || !state || view.drag) return;
  if (e.key === ' ' && t.tagName !== 'BUTTON') {
    e.preventDefault();
    view.space = true;
    desk.classList.add('hand');
    return;
  }
  if (e.key === 'Enter' && chosen().length === 1 && t.tagName !== 'BUTTON') {
    focusInspector();
    return;
  }
  if (e.key === 'Backspace' || e.key === 'Delete') {
    e.preventDefault();
    command('delete');
    return;
  }
  if (e.key.startsWith('Arrow')) {
    e.preventDefault();
    const ops = graphics('gesture.nudge', current(), state.selected, e.key, e.shiftKey);
    if (ops.length) edit(SciArrange.move(current(), state.selected, ops), '微调位置');
  }
});
document.addEventListener('keyup', (e) => {
  if (e.key === ' ') {
    view.space = false;
    desk.classList.toggle('hand', view.tool === 'hand');
  }
});
function setShapePrefs(data: ShapePreferences) {
  if (!state) return;
  state.shapePrefs = data;
  Palette.render();
}

function applySnapshot(type: SnapshotEvent, data: EditorSnapshot) {
  if (type === 'reset' || type === 'installed' || data.stencilDelta || data.photoDelta) scene.invalidate();
  if (data.photoDelta) {
    updatePhotos(data.photoDelta);
    delete data.photoDelta;
  }
  if (data.stencilDelta) {
    graphics('ShapeLibrary.sync', data.stencilDelta);
    delete data.stencilDelta;
  }
  const reset = type === 'reset' || !state || state.activePage !== data.activePage,
    old = state;
  data.appPrefs ??= initialPreferences;
  installSnapshot(data);
  if (!old || old.appPrefs?.theme !== state.appPrefs.theme) applyTheme(state.appPrefs.theme);
  if (!reset) refreshSettings();
  if (type === 'tick' && old) {
    frame({ statusOnly: true });
    if (
      dlg.open &&
      dialogType === 'agent' &&
      (old.access.length !== state.access.length || old.proposals.length !== state.proposals.length)
    )
      agents();
    return;
  }
  if (reset) {
    focusMember = null;
    RulerGuides.cancel();
    endTile();
    if (view.drag) drop(true);
    dlg.close();
    menu.hidden = true;
    view.tool = 'pointer';
    from = null;
    view.drag = null;
    view.panel = 'props';
    smallScreen();
    setTool('pointer', false);
  }
  if (type === 'installed') {
    dlg.close();
    view.slot = 'library';
    Palette.browse();
    $('#left').hidden = false;
  }
  if (old && !reset && old.selected.join() !== state.selected.join()) $('#right section').scrollTop = 0;
  if (
    old &&
    !reset &&
    old.doc.revision !== current().revision &&
    old.doc.documentId === current().documentId &&
    old.doc.nodes.length < current().nodes.length &&
    innerWidth <= 1000
  )
    $('#left').hidden = true;
  const onlySelection = type === 'selection' && !reset;
  frame({ statusOnly: onlySelection });
  if (onlySelection) {
    if (view.slot === 'layers') {
      const selected = new Set(state.selected);
      for (const row of document.querySelectorAll<HTMLElement>('.layers [data-select]')) {
        row.classList.toggle('on', selected.has(row.dataset.select!));
      }
    }
    if (view.panel !== 'history') inspector(true);
  } else {
    library();
    inspector();
  }
  if (
    reset ||
    (autofit &&
      (old.doc.boards[0].widthMm !== paper().widthMm || old.doc.boards[0].heightMm !== paper().heightMm))
  )
    fit();
  else if (!view.drag || !view.drag.moved) {
    if (!onlySelection) position();
    draw();
  }
  if (reset)
    requestAnimationFrame(() =>
      $('.page-list [aria-current]')?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' }),
    );
  if (focusMember && state.selected.length === 1 && state.selected[0] === focusMember) {
    focusMember = null;
    focusInspector();
  }
  if (type === 'pair' && !dlg.open) agents();
  else if (dlg.open && dialogType === 'agent') agents();
  else if (dlg.open && dialogType === 'plugins') plugins();
}

export const surface = {
  command,
  checks,
  tip,
  refreshLanguage,
  setAppPrefs,
  setGridPrefs,
  setSnapping,
  setShapePrefs,
  applySnapshot,
};
