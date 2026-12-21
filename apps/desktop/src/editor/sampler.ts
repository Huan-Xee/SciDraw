import { tr } from '../i18n.ts';
import { desk, icon } from './elements';
import { chosen, current, edit, pointer, state, tip } from './session';
import { workshop } from './panel';
import type { Point } from './model';

// Only Rust sees the temporary raster. One request at a time is enough for a
// live swatch. Pointerdown always samples the final pointer position itself.
export function createSampler(refreshActions: () => void) {
  const swatch = document.createElement('div');
  swatch.id = 'color-sample';
  swatch.innerHTML = '<i></i><b></b>';
  swatch.hidden = true;
  swatch.setAttribute('aria-hidden', 'true');
  document.body.append(swatch);
  const panel = document.createElement('div');
  panel.id = 'color-target';
  panel.hidden = true;
  panel.setAttribute('role', 'toolbar');
  desk.append(panel);
  let running = false;
  let epoch = 0;
  let token = '';
  let role = '';
  let ids: string[] = [];
  let context: Parameters<typeof workshop>[0];
  let next: Point | null = null;
  let loading = false;
  let committing = false;
  function alive(ticket: number) {
    return (
      running &&
      ticket === epoch &&
      context.pageId === state.activePage &&
      context.documentId === current().documentId &&
      context.revision === current().revision &&
      ids.join() === state.selected.join()
    );
  }
  function stop() {
    if (!running) return;
    const old = token;
    running = false;
    ++epoch;
    next = null;
    token = '';
    loading = committing = false;
    swatch.hidden = panel.hidden = true;
    desk.classList.remove('sampling');
    refreshActions();
    if (old) void workshop(context, { kind: 'colorStop', token: old }).catch(() => {});
  }
  function select(key: string) {
    role = key;
    for (const b of panel.querySelectorAll<HTMLButtonElement>('[data-role]'))
      b.setAttribute('aria-pressed', String(b.dataset.role === key));
    desk.focus();
  }
  panel.addEventListener('click', (event) => {
    if (!(event.target instanceof Element)) return;
    const b = event.target.closest('button');
    if (b?.dataset.role) select(b.dataset.role);
    else if (b) stop();
  });
  function fail(ticket: number, e: unknown) {
    if (ticket === epoch) {
      stop();
      tip(e instanceof Error ? e.message : String(e), true);
    }
  }
  async function start() {
    stop();
    const source = chosen().find((o) => !o.snapshot && !o.locks?.style && !o.locked);
    if (!source) return tip(tr('请先选择可编辑的对象'), true);
    ids = [...state.selected];
    const ticket = ++epoch;
    running = true;
    const ctx = { revision: current().revision, documentId: current().documentId, pageId: state.activePage };
    context = ctx;
    desk.classList.add('sampling');
    desk.focus();
    try {
      const style = await workshop(ctx, { kind: 'styleSample', id: source.id });
      if (!alive(ticket)) return;
      const channels = [
        ['fill', tr('填充')],
        ['accent', tr('描边')],
        ['ink', tr('文字')],
      ] as const;
      const options = channels.filter(([key]) => Object.hasOwn(style, key));
      if (!options.length) throw Error(tr('请先选择可编辑的对象'));
      const handle = await workshop(ctx, { kind: 'colorStart' });
      if (!alive(ticket)) {
        void workshop(ctx, { kind: 'colorStop', token: handle }).catch(() => {});
        return;
      }
      token = handle;
      panel.innerHTML =
        icon('sampler') +
        options.map(([key, label]) => `<button data-role="${key}">${label}</button>`).join('') +
        `<button title="Esc" aria-label="${tr('取消')}">${icon('close', 15)}</button>`;
      panel.setAttribute('aria-label', tr('吸管取色'));
      panel.hidden = false;
      select(options[0]![0]);
      void poll();
    } catch (e) {
      fail(ticket, e);
    }
  }
  async function poll() {
    if (!token || !next || loading || committing) return;
    loading = true;
    const point = next,
      ticket = epoch;
    next = null;
    try {
      const hex = await workshop(context, { kind: 'colorAt', token, point });
      if (!alive(ticket)) return;
      swatch.hidden = !hex;
      if (hex) {
        swatch.querySelector('i')!.style.backgroundColor = hex;
        swatch.querySelector('b')!.textContent = hex;
      }
    } catch (e) {
      fail(ticket, e);
    } finally {
      if (ticket === epoch) {
        loading = false;
        if (next) requestAnimationFrame(poll);
      }
    }
  }
  function move(e: PointerEvent) {
    if (!running) return;
    if (!(e.target instanceof Node) || !desk.contains(e.target) || panel.contains(e.target)) {
      swatch.hidden = true;
      next = null;
      return;
    }
    swatch.style.transform = `translate(${e.clientX + 16}px,${e.clientY + 16}px)`;
    next = pointer(e);
    void poll();
  }
  function down(e: PointerEvent) {
    if (!running) return false;
    if (e.target instanceof Node && panel.contains(e.target)) return true;
    e.preventDefault();
    if (!token || committing) return true;
    const ticket = epoch;
    const channel = role;
    committing = true;
    void workshop(context, { kind: 'colorAt', token, point: pointer(e) })
      .then((hex) => {
        if (!alive(ticket)) return;
        committing = false;
        if (!hex) return;
        stop();
        edit([{ op: 'style.brush', ids, style: { [channel]: hex } }], tr('吸管取色'));
      })
      .catch((e) => fail(ticket, e));
    return true;
  }
  function refresh() {
    if (running && !alive(epoch)) stop();
  }
  window.addEventListener('blur', stop);
  desk.addEventListener('pointerleave', () => {
    swatch.hidden = true;
  });
  return { active: () => running, start, stop, refresh, move, down };
}
