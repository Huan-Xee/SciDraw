import { button, esc } from './elements';
import { graphics } from './graphics';
import type { EditorSnapshot } from './model';
import { current, state } from './session';

type Proposal = EditorSnapshot['proposals'][number];
const kinds = [
  ['created', '新增'],
  ['updated', '修改'],
  ['deleted', '移除'],
  ['rerouted', '改道'],
] as const;

export function reviewSlot(p: Proposal, index: number) {
  if (!p.valid || !p.preview) return '<p>画板或选区已经变化，请重新获取预览。</p>';
  const legend = kinds
    .map(([kind, label]) => {
      const n = p.diff[kind].length;
      return n ? `<span class="${kind}">${label} ${n}</span>` : '';
    })
    .join('');
  return `<div class="review" data-review="${index}">
    <div class="spread"><div class="legend">${legend}</div>${button('reviewView', '查看对比', '', 'padded')}</div>
    <div class="proof-pair"></div></div>`;
}

// Mount at most one pair of SVG trees. A queue of ten proposals must not
// instantiate twenty full copies of a large artwork in WebKit.
export function review(el?: Element) {
  const slot = el?.closest<HTMLElement>('.review') ?? document.querySelector<HTMLElement>('dialog .review');
  if (!slot) return;
  const p = state.proposals[Number(slot.dataset.review)];
  if (!p?.preview || !p.valid) return;
  const pair = slot.querySelector<HTMLElement>('.proof-pair')!;
  const control = slot.querySelector('button')!;
  if (pair.childElementCount) {
    const all = pair.classList.toggle('full');
    for (const svg of pair.querySelectorAll('figure > svg'))
      svg.setAttribute('viewBox', all ? pair.dataset.full! : pair.dataset.focus!);
    control.textContent = all ? '聚焦改动' : '查看全图';
    return;
  }
  for (const other of document.querySelectorAll<HTMLElement>('dialog .review')) {
    const old = other.querySelector('.proof-pair')!;
    old.replaceChildren();
    old.classList.remove('full');
    other.querySelector('button')!.textContent = '查看对比';
    other.querySelector('button')!.hidden = false;
    const approve = other.closest('.card')!.querySelector<HTMLButtonElement>('[data-action="approve"]')!;
    approve.disabled = true;
  }
  const { left, right, focus, full } = graphics('art.compare', current(), p.preview, p.diff);
  const pane = (label: string, body: string) =>
    `<figure><figcaption>${label}</figcaption><svg role="img" aria-label="${label}" viewBox="${esc(focus)}" stroke-linejoin="round">${body}</svg></figure>`;
  pair.dataset.full = full;
  pair.dataset.focus = focus;
  pair.innerHTML = pane('修改前', left) + pane('修改后', right);
  control.textContent = '查看全图';
  control.hidden = focus === full;
  slot.closest('.card')!.querySelector<HTMLButtonElement>('[data-action="approve"]')!.disabled = false;
}
