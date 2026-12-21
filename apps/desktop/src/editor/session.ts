import { isWindows, message, tr } from '../i18n.ts';
import type { Panels } from '../editor';
import type { Diagram, Drag, EditorSnapshot, Item, Op } from './model';
import { $, board, button, canvas, dlg, esc, ib } from './elements';
import { graphics } from './graphics';

// Persistent edits always go through the native engine. Only the local
// viewport and in-progress input are mutable before the next snapshot.
export let state: EditorSnapshot;
export function installSnapshot(snapshot: EditorSnapshot) {
  if (indexed && indexed !== snapshot.doc) {
    indexed = undefined;
    byId.clear();
  }
  state = window.snapshot = snapshot;
}
export const view: Panels & {
  drag: Drag | null;
  space: boolean;
  unit: number;
  hoverTile: string | null;
} = { slot: 'library', panel: 'props', tool: 'pointer', drag: null, space: false, unit: 4, hoverTile: null };
export let dialogType = '';
let toastTimer: number | undefined;
export const current = () => state.doc,
  paper = () => current().boards[0];
export const objs = () => [...current().nodes, ...current().edges];
let indexed: Diagram | undefined;
let byId = new Map<string, Item>();
export function find(k?: string) {
  if (!k) return;
  if (indexed !== current()) {
    indexed = current();
    byId = new Map(objs().map((item) => [item.id, item]));
  }
  return byId.get(k);
}
export const chosen = () => state.selected.map(find).filter((n): n is Item => !!n);
export const nodeTitle = (n?: Item) => (!n ? '' : n.from ? tr('端口连线') : n.name);
export const post = (action: string, fields: Record<string, unknown> = {}) =>
  window.post(
    action,
    ['edit', 'select', 'page', 'check'].includes(action) && state?.activePage
      ? { ...fields, pageId: state.activePage }
      : fields,
  );
export const edit = (ops: Op[], label: string) => post('edit', { revision: current().revision, ops, label });
export function tip(t: string, error = false) {
  t = message(t);
  if (dlg.open) {
    $('#problem').className = error ? '' : 'positive';
    $('#problem').textContent = t;
    return;
  }
  const el = $('#toast');
  el.textContent = t;
  el.className = error ? 'error' : '';
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => (el.hidden = true), error ? 4500 : 2500);
}
// WebKit may deliver a queued close event after the next dialog has opened.
const releases = new Set<() => void>();
export function onDismiss(release: () => void) {
  releases.add(release);
}
function dismiss() {
  for (const release of releases) release();
  releases.clear();
}
// The settings page supplies React controls while sharing the editor modal,
// dismissal lifecycle and focus trap with the other tools.
export function mountPage(type: string) {
  dismiss();
  dialogType = type;
  const mount = document.createElement('div');
  mount.id = type + '-page';
  dlg.replaceChildren(mount);
  dlg.setAttribute('aria-labelledby', type + '-title');
  onDismiss(() => dlg.removeAttribute('aria-labelledby'));
  return mount;
}
export function show(type: string, title: string, body: string, actions = '') {
  dismiss();
  dialogType = type;
  dlg.innerHTML = `<div class="spread"><h2>${esc(title)}</h2>${ib('close', tr('关闭'))}</div><div class="body">${body}</div><div id="problem" role="alert"></div>${actions ? `<div class="foot">${actions}</div>` : ''}`;
  if (!dlg.open) dlg.showModal();
}
export const cancel = () => button('close', tr('取消'), '', 'padded');
export function candidate(doc: Pick<Diagram, 'boards' | 'nodes' | 'edges' | 'order'>) {
  return graphics('art.candidate', doc);
}
export function pointerSpace() {
  // WebView2 rounds the CSS width and height separately at fractional DPI.
  // Use the actual uniform SVG viewBox scale and its centered origin for both
  // endpoints and deltas. The unmounted canvas has no usable screen matrix.
  const m = isWindows && canvas.getScreenCTM();
  if (m && m.a > 0 && m.a === m.d && !m.b && !m.c) {
    return { left: m.e, top: m.f, unit: m.a };
  }
  const r = board.getBoundingClientRect();
  return { left: r.left, top: r.top, unit: view.unit };
}
export function pointer(e: MouseEvent, space = pointerSpace()) {
  return graphics('view.pointer', e.clientX, e.clientY, space.left, space.top, space.unit);
}
dlg.addEventListener('close', () => {
  if (dlg.open) return;
  dismiss();
  dialogType = '';
  dlg.replaceChildren();
});
