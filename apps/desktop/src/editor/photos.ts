import { $, $$, dlg, esc, fmt, icon } from './elements';
import { mediaForm, sourcePanel, type Area } from './media';
import { field, number, panel, val, type PhotoInfo, type PhotoRequest } from './panel';
import { candidate, onDismiss, post, tip } from './session';
import type { Shape } from './model';
import './styles/photos.css';

type Mark = { x: number; y: number; text: string; side: string };
interface Settings {
  tone: string;
  original: [number, number];
  scale?: { perPixel: number; length: number; unit: string; corner: string } | null;
  inset?: { crop: Area; zoom: number; corner: string } | null;
  marks: Mark[];
}
const corners = [
  ['tl', '左上'],
  ['tr', '右上'],
  ['bl', '左下'],
  ['br', '右下'],
];
const input = (key: string) => $<HTMLInputElement>('#photo-' + key);
const read = (key: string) => val('photo-' + key);
const check = (key: string) => input(key).checked;
const select = (key: string, label: string, rows: string[][], value: string) =>
  `<label>${label}<select id="photo-${key}">${rows.map(([v, title]) => `<option value="${v}" ${value === v ? 'selected' : ''}>${title}</option>`).join('')}</select></label>`;
const toggle = (key: string, label: string, enabled = false) =>
  `<label class="sci-toggle"><input type="checkbox" id="photo-${key}" ${enabled ? 'checked' : ''}>${label}</label>`;
const name = (pair: [number, number]) => pair.join(' × ');

export function photos(target?: Shape) {
  if (target?.locks.params) {
    tip('请先解锁照片参数。', true);
    return;
  }
  const old = target?.params as Settings | undefined,
    scale = old?.scale,
    inset = old?.inset;
  const p = panel(
    'photo',
    target ? '编辑照片与标注' : '实验照片与显微图',
    `<div class="media-columns photo-grid">
      <div class="media-stack">
        ${mediaForm(true)}
        <div class="photo-controls">
        ${
          target
            ? ''
            : select(
                'limit',
                '嵌入图像 · 长边上限',
                [4096, 3072, 2048, 1536, 1024, 768].map((v) => [String(v), v + ' px']),
                '4096',
              )
        }
        ${select(
          'tone',
          '标注样式',
          [
            ['light', '白字深底'],
            ['dark', '黑字浅底'],
          ],
          old?.tone ?? 'light',
        )}
        </div>
        <p id="photo-size">工程保存单帧 sRGB PNG 副本，每张上限 6 MiB。保留原文件用于定量分析。</p>
        <div id="photo-resize" hidden>${toggle('accept', '同意按上述尺寸缩小工程副本')}</div>
        <div class="photo-annotations"><div class="spread"><b>箭头标注</b><button id="photo-mark" class="secondary" disabled>${icon('plus', 14)}添加标注</button></div>
        <p id="photo-pick">添加后可点击原图定位箭头，也可填写百分比。</p>
        <div id="photo-marks"></div></div>
      </div>
      <div class="media-stack photo-options">
        <div id="photo-result"><div class="media-placeholder">选择照片后预览比例尺和局部放大</div></div>
        <p id="photo-info"></p>
        <div class="photo-setting">${toggle('scale', '显示比例尺', !!scale)}
          <div id="photo-calibration" hidden>
            <div class="photo-controls">
              <label>原图每像素长度<input id="photo-per" type="number" step="any" min="0" value="${scale?.perPixel ?? ''}" placeholder="须按实验标定"></label>
              ${select(
                'unit',
                '长度单位',
                ['nm', 'µm', 'mm', 'cm', 'm'].map((v) => [v, v]),
                scale?.unit ?? 'µm',
              )}
              <label>比例尺长度<input id="photo-length" type="number" step="any" min="0" value="${scale?.length ?? ''}" placeholder="实际长度"></label>
              ${select('position', '比例尺位置', corners, scale?.corner ?? 'bl')}
            </div>
            <p id="photo-calculation">请使用仪器提供的标定。原图为正方形像素，长度单位须一致。</p>
          </div>
        </div>
        <div class="photo-setting">${toggle('enlarge', '局部放大', !!inset)}
          <div id="photo-inset" hidden><div class="photo-controls">
            ${field('photo-zoom', '放大倍数', inset?.zoom ?? 2, 1.1, 20)}
            ${select('corner', '放大图位置', [['auto', '自动避让'], ...corners], inset?.corner ?? 'auto')}
          </div><p>在原图上拖动框选，或展开“精确选区”填写百分比。</p></div>
        </div>
        ${target ? '' : toggle('current', '插入当前画板')}
      </div></div>`,
    target ? '应用修改' : '添加为新画板',
  );
  const result = $('#photo-result'),
    info = $('#photo-info'),
    markList = $('#photo-marks'),
    add = $<HTMLButtonElement>('#photo-mark');
  let prepared: PhotoInfo | undefined,
    proposal: PhotoRequest | undefined,
    preparedPage = '',
    selectionValid = false,
    serial = 0,
    request = 0;
  let timer = 0,
    picking: number | undefined;
  const media = sourcePanel(p, true, (ready, selected) => {
    selectionValid = ready;
    if (!ready) {
      invalidate();
      return;
    }
    input('enlarge').checked = selected;
    if (target && media.source()) $('#media-hint').textContent = '工程副本 ' + $('#media-hint').textContent;
    const key = pageKey();
    if (key !== preparedPage && !target) {
      if (preparedPage) {
        // A different experimental image may have a different calibration.
        input('scale').checked = false;
        input('per').value = input('length').value = '';
        marks.splice(0);
        drawMarks();
        pick();
      }
      preparedPage = key;
      void prepare();
    } else update();
  });
  const pageKey = () => media.ticket() + '-' + media.source()?.page;
  const marks = (old?.marks ?? []).map((m) => ({ ...m }));
  const pick = (i?: number) => {
    picking = i;
    media.pick(
      i === undefined
        ? undefined
        : (x, y) => {
            const m = marks[i];
            if (!m) return;
            m.x = x;
            m.y = y;
            pick();
            drawMarks();
            update();
          },
    );
    const active = i !== undefined;
    $('#photo-pick').textContent = active
      ? `请在原图点击第 ${i + 1} 处箭头的目标。`
      : '点击“定位”在原图选点，或填写距左边和上边的百分比。';
    $('#photo-pick').classList.toggle('active', active);
    for (const b of $$<HTMLButtonElement>('#photo-marks [data-pin]')) {
      b.setAttribute('aria-pressed', String(Number(b.dataset.pin) === i));
    }
  };
  const drawMarks = () => {
    markList.innerHTML = marks
      .map(
        (m, i) => `<div class="photo-mark-row" data-row="${i}">
       <label>标注 ${i + 1}<input type="text" maxlength="32" id="mark-text-${i}" value="${esc(m.text)}"></label>
       ${field('mark-x-' + i, '左 · %', Number((m.x * 100).toFixed(4)), 0, 100)}
       ${field('mark-y-' + i, '上 · %', Number((m.y * 100).toFixed(4)), 0, 100)}
       ${select(
         'side-' + i,
         '标签位置',
         [
           ['left', '左侧'],
           ['right', '右侧'],
           ['above', '上方'],
           ['below', '下方'],
         ],
         m.side,
       )}
       <button class="secondary" data-pin="${i}" title="在原图上点选标注位置">定位</button>
       <button data-remove="${i}" aria-label="移除第 ${i + 1} 个标注">${icon('close', 14)}</button></div>`,
      )
      .join('');
    for (const b of $$<HTMLButtonElement>('#photo-marks [data-pin]'))
      b.onclick = () => pick(picking === Number(b.dataset.pin) ? undefined : Number(b.dataset.pin));
    for (const b of $$<HTMLButtonElement>('#photo-marks [data-remove]'))
      b.onclick = () => {
        marks.splice(Number(b.dataset.remove), 1);
        pick();
        drawMarks();
        update();
      };
    add.disabled = !prepared || marks.length >= 12;
  };
  add.onclick = () => {
    if (marks.length >= 12) return;
    const i = marks.length;
    marks.push({ x: 0.5, y: 0.5, text: `标注 ${i + 1}`, side: 'right' });
    drawMarks();
    pick(i);
    $<HTMLInputElement>('#mark-text-' + i).select();
    update();
  };
  function invalidate() {
    clearTimeout(timer);
    p.ok.disabled = true;
    proposal = undefined;
    info.textContent = '';
    result.replaceChildren();
    tip('');
    return ++serial;
  }
  function showSettings() {
    $('#photo-calibration').hidden = !check('scale');
    $('#photo-inset').hidden = !check('enlarge');
    if (!target) p.ok.textContent = check('current') ? '插入当前画板' : '添加为新画板';
    if (check('scale')) {
      const per = number('photo-per'),
        length = number('photo-length');
      $('#photo-calculation').textContent =
        per > 0 && length > 0 && prepared
          ? `主图的比例尺对应原图 ${fmt(length / per)} px，约占宽度 ${fmt((100 * length) / per / prepared.original[0])}%。请核对仪器标定。`
          : '填写标定数据，长度单位须一致。按原图水平方向的像素计算。';
    }
  }
  function update() {
    const id = invalidate();
    showSettings();
    const page = media.source();
    if (!page || !prepared || !selectionValid) {
      result.innerHTML = '<div class="media-placeholder">请选择有效的图片和区域</div>';
      return;
    }
    const scaled = prepared.pixels.some((n, i) => n !== prepared!.original[i]);
    $('#photo-resize').hidden = !!target || !scaled;
    $('#photo-size').textContent =
      `原图 ${name(prepared.original)} px · 嵌入 ${name(prepared.pixels)} px · PNG ${(prepared.bytes / 1048576).toFixed(2)} MiB${scaled ? ' · 按原图标定' : ''}`;
    if (check('enlarge') && $('#media-mask')?.hidden) {
      p.error('请先在原图上框选需要放大的区域。');
      return;
    }
    if (check('scale') && (!(number('photo-per') > 0) || !(number('photo-length') > 0))) {
      p.error('显示比例尺前请填写原图每像素长度和比例尺长度。');
      return;
    }
    const settings = {
      tone: read('tone'),
      scale: check('scale')
        ? {
            perPixel: number('photo-per'),
            unit: read('unit'),
            length: number('photo-length'),
            corner: read('position'),
          }
        : null,
      inset: check('enlarge')
        ? { crop: media.area(), zoom: number('photo-zoom'), corner: read('corner') }
        : null,
      marks: marks.map((m) => ({ ...m })),
    };
    const fields = {
      ticket: media.ticket(),
      id: target?.id,
      current: !target && check('current'),
      key: prepared.key,
      settings,
    };
    timer = window.setTimeout(async () => {
      try {
        if (id !== serial || !p.valid()) return;
        const r = await p.request({ kind: 'photoDraft', ...fields });
        if (!r || id !== serial) return;
        const html = candidate(r.board);
        result.innerHTML = html;
        for (const el of $$<SVGImageElement>('#photo-result image')) el.setAttribute('href', page.url);
        info.textContent = `主图 ${Math.round(r.ppi)} ppi${r.zoomPpi ? ' · 放大图 ' + Math.round(r.zoomPpi) + ' ppi' : ''} · ${fmt(r.board.boards[0].widthMm)} × ${fmt(r.board.boards[0].heightMm)} mm`;
        if (!target && scaled && !check('accept')) {
          tip('请确认缩小后的嵌入尺寸。');
          return;
        }
        proposal = fields;
        p.ok.disabled = false;
      } catch (e) {
        if (id === serial && p.alive()) {
          p.error(e);
          result.innerHTML = '<div class="media-placeholder">请核对选区与标注参数</div>';
        }
      }
    }, 100);
  }
  async function prepare() {
    const token = ++request;
    invalidate();
    prepared = undefined;
    add.disabled = true;
    input('accept').checked = false;
    $('#photo-resize').hidden = true;
    if (!media.source()) return;
    $('#photo-size').textContent = '正在准备单帧 sRGB PNG 副本…';
    try {
      const data = await media.request<PhotoInfo>({ kind: 'preparePhoto', limit: Number(read('limit')) });
      if (!p.valid() || request !== token) return;
      prepared = data;
      add.disabled = marks.length >= 12;
      update();
    } catch (e) {
      if (request === token && p.alive()) {
        $('#photo-size').textContent = '可调整嵌入尺寸，原始文件保持不变。';
        p.error(e);
      }
    }
  }
  p.root.oninput = (e) => {
    const el = e.target as HTMLElement;
    if (el.closest('.media-pane')) return;
    if (el.id === 'photo-limit') {
      void prepare();
      return;
    }
    const row = el.closest<HTMLElement>('[data-row]');
    if (row) {
      const i = Number(row.dataset.row),
        m = marks[i];
      if (m) {
        if (el.id === 'mark-x-' + i) m.x = number(el.id) / 100;
        else if (el.id === 'mark-y-' + i) m.y = number(el.id) / 100;
        else if (el.id === 'mark-text-' + i) m.text = val(el.id);
        else m.side = read('side-' + i);
      }
    }
    update();
  };
  p.ok.onclick = () => {
    if (!p.valid() || p.ok.disabled || !proposal) return;
    post('photoCommit', { ...p.token, ...proposal });
    dlg.close();
  };
  onDismiss(() => {
    request++;
    serial++;
    clearTimeout(timer);
  });
  showSettings();
  drawMarks();
  if (target) {
    $<HTMLButtonElement>('#media-open').hidden = true;
    void p
      .request({ kind: 'photoExisting', id: target.id })
      .then(async (r) => {
        if (!r || !p.valid()) return;
        prepared = r;
        add.disabled = marks.length >= 12;
        await media.restore(r.ticket, inset?.crop);
      })
      .catch(p.error);
  }
}
