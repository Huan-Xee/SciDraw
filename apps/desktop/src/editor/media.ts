import { tr, th } from '../i18n.ts';
import { $, fmt, icon } from './elements';
import { graphics, photoUrl } from './graphics';
import { onDismiss, post, tip } from './session';
import { number, type panel } from './panel';
import './styles/media.css';

export type Area = [number, number, number, number];
interface Preview {
  width: number;
  height: number;
  page: number;
  pages: number;
  source: [number, number];
  url: string;
}
export type Panel = ReturnType<typeof panel>;
export const mediaForm = (photo = false) => `<div class="media-pane">
  <div class="media-tools">
    <button id="media-open" class="secondary">${icon('open', 16)}${photo ? tr('打开照片…') : tr('打开 PDF 或图片…')}</button>
    <div id="media-pages" hidden>
      <button id="media-previous" aria-label="${th('上一页')}">‹</button>
      <input type="number" min="1" step="1" id="media-page" aria-label="${th('页码')}" value="1"><span id="media-total"></span>
      <button id="media-next" aria-label="${th('下一页')}">›</button>
    </div>
    <button id="media-reset" disabled>${th('重置选区')}</button>
  </div>
  <div id="media-surface">
    <div id="media-empty">${icon('grid', 32)}<b>${photo ? tr('实验照片与显微图') : tr('从插图提取流程结构')}</b>
    <p>${th('{0} · 最大 32 MiB', photo ? tr('PNG、JPEG、TIFF、HEIC 或 WebP') : tr('PDF、PNG、JPEG、TIFF、HEIC 或 WebP'))}</p></div>
    <div id="media-photo" hidden><img draggable="false" alt="${th('当前页，拖动框选区域')}"><div id="media-mask" hidden></div></div>
  </div>
  <div class="media-tools"><p id="media-hint" role="status">${photo ? tr('打开照片后可拖动框选放大区域。') : tr('打开文件后可切页并拖动框选一张图。')}</p></div>
  <details id="media-precise" hidden><summary>${th('精确选区 · %')}</summary><div class="area-fields">
    ${[tr('左'), tr('上'), tr('宽'), tr('高')].map((label, i) => `<label>${label}<input id="area-${i}" type="number" min="0" max="100" step="any"></label>`).join('')}
  </div></details>
</div>`;

export function sourcePanel(p: Panel, photo: boolean, changed: (loaded: boolean, selected: boolean) => void) {
  let ticket = '',
    page: Preview | undefined,
    version = 0,
    previewUrl = '';
  const full: Area = [0, 0, 1, 1];
  let area: Area = full;
  const photoBox = $('#media-photo'),
    img = $<HTMLImageElement>('#media-photo img'),
    mask = $('#media-mask');
  const pageNo = $<HTMLInputElement>('#media-page'),
    reset = $<HTMLButtonElement>('#media-reset'),
    open = $<HTMLButtonElement>('#media-open');
  const current = (token: number) => token === version && p.valid();
  const say = (text: string) => {
    $('#media-hint').textContent = text;
  };
  const update = (value: Area, fromForm = false) => {
    if (!page) return;
    area = value;
    const [left, top, width, height] = area;
    const valid =
      area.every(Number.isFinite) &&
      left >= 0 &&
      top >= 0 &&
      width >= 0.001 &&
      height >= 0.001 &&
      left + width <= 1.0000001 &&
      top + height <= 1.0000001;
    mask.hidden = !valid || (width === 1 && height === 1);
    Object.assign(mask.style, {
      left: left * 100 + '%',
      top: top * 100 + '%',
      width: width * 100 + '%',
      height: height * 100 + '%',
    });
    if (!fromForm)
      area.forEach((v, i) => {
        $<HTMLInputElement>('#area-' + i).value = String(Number((v * 100).toFixed(6)));
      });
    const size = photo ? `${page.source[0]} × ${page.source[1]} px` : tr('第 {0} 页', page.page);
    say(
      !valid
        ? tr('请在图内选择有效区域。')
        : mask.hidden
          ? size + (photo ? tr(' · 在图上框选放大区域') : tr(' · 当前为整页，可拖动框选'))
          : tr('{0} · 选区 {1}% × {2}%', size, fmt(width * 100), fmt(height * 100)),
    );
    changed(valid, !mask.hidden);
  };
  const release = () => {
    version++;
    if (ticket) post('mediaClose', { ticket });
    ticket = '';
    page = undefined;
    img.removeAttribute('src');
    if (previewUrl) URL.revokeObjectURL(previewUrl);
  };
  onDismiss(release);
  async function load(n: number, choose = false) {
    if (!p.valid()) return;
    const seq = ++version;
    tip('');
    try {
      if (choose) {
        open.disabled = true;
        const r = await p.request({ kind: 'mediaOpen', photo });
        if (!r || !current(seq)) return;
        ticket = r.ticket;
      }
      changed(false, false);
      page = undefined;
      photoBox.hidden = true;
      reset.disabled = true;
      $('#media-precise').hidden = true;
      $('#media-empty').hidden = false;
      say(tr('正在读取…'));
      const result = (await window.sciMedia({
        ...p.token,
        ticket,
        kind: 'preview',
        page: n,
        photo,
      })) as Preview;
      if (!current(seq)) return;
      if (previewUrl) URL.revokeObjectURL(previewUrl);
      if (photo) {
        previewUrl = photoUrl(result.url.slice(result.url.indexOf(',') + 1));
        result.url = previewUrl;
      }
      img.src = result.url;
      await img.decode();
      if (!current(seq)) return;
      page = result;
      pageNo.max = String(page.pages);
      pageNo.value = String(n);
      $('#media-total').textContent = '/ ' + page.pages;
      $('#media-pages').hidden = page.pages < 2;
      $<HTMLButtonElement>('#media-previous').disabled = n === 1;
      $<HTMLButtonElement>('#media-next').disabled = n === page.pages;
      $('#media-empty').hidden = true;
      photoBox.hidden = false;
      reset.disabled = false;
      $('#media-precise').hidden = false;
      update(full);
    } catch (e) {
      if (current(seq)) {
        say(tr('请检查文件或页码。'));
        p.error(e);
      }
    } finally {
      if (p.alive()) open.disabled = false;
    }
  }
  open.onclick = () => void load(1, true);
  pageNo.onchange = () => {
    if (!pageNo.checkValidity() || !pageNo.value) {
      pageNo.value = String(page?.page ?? 1);
      tip(tr('页码超出范围。'), true);
      return;
    }
    void load(number('media-page'));
  };
  $('#media-next').onclick = () => void load(number('media-page') + 1);
  $('#media-previous').onclick = () => void load(number('media-page') - 1);
  reset.onclick = () => update(full);
  $('#media-precise').oninput = () =>
    update(
      [number('area-0') / 100, number('area-1') / 100, number('area-2') / 100, number('area-3') / 100],
      true,
    );
  let point: ((x: number, y: number) => void) | undefined;
  let drag: { x: number; y: number; id: number; initial: Area } | undefined;
  photoBox.onpointerdown = (e) => {
    if (!page || e.button !== 0) return;
    e.preventDefault();
    if (point) {
      const b = img.getBoundingClientRect();
      const region = graphics(
        'view.region',
        e.clientX,
        e.clientY,
        e.clientX,
        e.clientY,
        b.left,
        b.top,
        b.width,
        b.height,
      );
      point(region[0], region[1]);
      return;
    }
    if (e.isTrusted) photoBox.setPointerCapture(e.pointerId);
    drag = { x: e.clientX, y: e.clientY, id: e.pointerId, initial: area };
  };
  photoBox.onpointermove = (e) => {
    if (!drag || drag.id !== e.pointerId) return;
    const b = img.getBoundingClientRect();
    update(graphics('view.region', drag.x, drag.y, e.clientX, e.clientY, b.left, b.top, b.width, b.height));
  };
  photoBox.onpointerup = (e) => {
    if (drag?.id !== e.pointerId) return;
    const prior = drag.initial;
    drag = undefined;
    if (area[2] < 0.001 || area[3] < 0.001) update(prior);
  };
  photoBox.onpointercancel = () => {
    if (drag) update(drag.initial);
    drag = undefined;
  };
  return {
    source: () => page,
    ticket: () => ticket,
    pick: (fn?: typeof point) => {
      point = fn;
    },
    restore: async (id: string, area: Area = full) => {
      ticket = id;
      open.hidden = true;
      await load(1);
      if (p.alive() && page) update(area);
    },
    area: () => area,
    request: <T>(fields: Record<string, unknown>) => {
      if (!page || !ticket || !p.valid()) return Promise.reject(Error(tr('请先打开图片。')));
      return window.sciMedia({ ...p.token, ticket, page: page.page, crop: area, ...fields }) as Promise<T>;
    },
  };
}
