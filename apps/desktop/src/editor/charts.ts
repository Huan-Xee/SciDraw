import { tr, th } from '../i18n.ts';
import { $, $$, dlg, esc, icon } from './elements';
import { image, panel, val, type ChartResult, type TableData } from './panel';
import { edit, onDismiss, post, tip } from './session';
import type { Shape } from './model';
import './styles/media.css';
import './styles/charts.css';

const toggle = (key: string, label: string, active: boolean) =>
  `<label class="sci-toggle"><input type="checkbox" id="chart-${key}" ${active ? 'checked' : ''}>${label}</label>`;
const check = (key: string) => $<HTMLInputElement>('#chart-' + key).checked;
const write = (data: string[][]) =>
  data
    .map((row) =>
      row
        .map((v) =>
          /["\n\t,;]/.test(v) || (row.length === 1 && !v) ? '"' + v.replaceAll('"', '""') + '"' : v,
        )
        .join('\t'),
    )
    .join('\n');
const print = (x: number) => String(x);
export function chart(target?: Shape) {
  const sample = `${tr('时间 (h)')}	${tr('对照组')}	${tr('处理组 A')}	${tr('处理组 B')}
0	1.2	1.3	1.1
1	1.9	2.4	2.7
2	2.5	3.6	4.2
3	3	4.5	5.9
4	3.6	5.1	7.5
5	3.7	5.7	8.3
6	3.9	6.2	9.2
7	4.2	6.4	9.9
8	4.1	6.7	10.4`;
  const kinds = [
    ['line', tr('折线图')],
    ['scatter', tr('散点图')],
    ['box', tr('箱线图')],
    ['heat', tr('热力图')],
  ] as const;
  if (target?.locks.params) {
    tip(tr('请先解锁图表参数。'), true);
    return;
  }
  const old = target?.params;
  const p = panel(
    'chart',
    target ? tr('编辑数据与图表') : tr('数据图表'),
    `<div class="media-columns chart-grid">
    <div class="media-stack">
      <div class="media-tools"><button id="chart-open" class="secondary">${th('{0}导入 CSV / Excel…', icon('open', 15))}</button>
      <select id="chart-sheet" aria-label="${th('工作表')}" hidden></select><button id="chart-sample">${th('载入示例')}</button></div>
      <div class="chart-paste"><label for="chart-source">${th('编辑或粘贴表格')}</label>${toggle('header', tr('首行为列名'), old?.header !== false)}</div>
      <textarea id="chart-source" aria-label="${th('表格数据')}" wrap="off" spellcheck="false" rows="8">${esc(old ? write(old.data as string[][]) : sample)}</textarea>
      <p id="chart-note">${th('{0} 支持逗号、制表符和分号。', old ? tr('当前图表的数据副本') : tr('当前为示例数据，可直接替换。'))}</p>
      <div class="sci-cols">
        <label id="chart-axis">${th('横坐标 / 行名')}<select id="chart-x"></select></label>
        <label>${th('配色')}<select id="chart-palette"><option value="ocean">${th('海洋蓝绿')}</option><option value="contrast">${th('蓝橙对比')}</option><option value="mono">${th('灰阶')}</option></select></label>
      </div>
      <div><span class="chart-caption">${th('数值列')}</span><div id="chart-series"></div></div>
      <div>${toggle('all', tr('保存未绘制的列'), !!old)}<p id="chart-sharing"></p><p>${th('空值和 NA 按缺失值处理。授权 AI 读取图表时，会包含随工程保存的表格。')}</p></div>
    </div>
    <div class="media-stack">
      <div class="chart-kind" role="group" aria-label="${th('图表类型')}">${kinds.map(([key, label]) => `<button data-kind="${key}" aria-pressed="${key === (old?.kind ?? 'line')}">${label}</button>`).join('')}</div>
      <div id="sci-result"></div><div id="chart-stats" role="status"></div>
      <label>${th('图题')}<input id="chart-title" maxlength="120" placeholder="${th('可留空')}" value="${esc(old?.title ?? tr('不同处理组的时间响应'))}"></label>
      <div class="sci-cols"><label>${th('横轴标题')}<input id="chart-xLabel" maxlength="120" value="${esc(old?.xLabel ?? tr('时间 (h)'))}"></label><label>${th('纵轴标题')}<input id="chart-yLabel" maxlength="120" value="${esc(old?.yLabel ?? tr('响应值'))}"></label></div>
      <div class="chart-visibility">${toggle('legend', tr('图例 / 色标'), old?.legend !== false)}${toggle('markers', tr('数据点'), old?.markers !== false)}${toggle('values', tr('标记数值'), old?.values !== false)}
       ${target ? '' : toggle('current', tr('插入当前画板'), false)}</div>
    </div></div>`,
    target ? tr('保存图表修改') : tr('添加为新画板'),
  );
  const source = $<HTMLTextAreaElement>('#chart-source');
  const axis = $<HTMLSelectElement>('#chart-x');
  const sheet = $<HTMLSelectElement>('#chart-sheet');
  const stats = $('#chart-stats'),
    preview = $('#sci-result'),
    buttons = $('#chart-series');
  const kind = () => $('#sci-chart .chart-kind [aria-pressed="true"]').dataset.kind!;
  $<HTMLSelectElement>('#chart-palette').value = String(old?.palette ?? 'ocean');
  let rows: string[][] = (old?.data as string[][]) ?? [];
  let loaded = old ? source.value : '',
    ticket = '',
    revision = 0,
    timer: number | undefined;
  let proposal: ChartResult | undefined;
  const selected = () => $$<HTMLInputElement>('#chart-series input:checked').map((el) => Number(el.value));
  function map(reset: boolean) {
    const count = rows[0]?.length ?? 0;
    const x = reset ? (count > 1 ? 0 : -1) : axis.options.length ? Number(axis.value) : Number(old?.x ?? -1);
    const prev = reset ? [] : buttons.children.length ? selected() : (old?.series as number[] | undefined);
    const columns = Array.from({ length: count }, (_, i) =>
      check('header') && rows[0]?.[i] ? rows[0][i] : tr('列 {0}', i + 1),
    );
    axis.innerHTML =
      `<option value="-1">${th('按行序号')}</option>` +
      columns.map((name, i) => `<option value="${i}">${esc(name)}</option>`).join('');
    axis.value = String(x < count ? x : -1);
    buttons.innerHTML = columns
      .map(
        (name, i) =>
          `<label class="sci-toggle"><input type="checkbox" value="${i}" ${(!reset && prev ? prev.includes(i) : i !== x && i < 9) ? 'checked' : ''}>${esc(name)}</label>`,
      )
      .join('');
  }
  function invalidate() {
    clearTimeout(timer);
    proposal = undefined;
    p.ok.disabled = true;
    stats.textContent = '';
    preview.replaceChildren();
    tip('');
    return ++revision;
  }
  function update(reset = false, instant = false) {
    const id = invalidate();
    const type = kind();
    $('#chart-markers').closest('label')!.hidden = type !== 'line';
    $('#chart-values').closest('label')!.hidden = type !== 'heat';
    $('#chart-legend').closest('label')!.hidden = type === 'box';
    $('#chart-axis').hidden = type === 'box';
    const current = !target && check('current');
    if (!target) p.ok.textContent = current ? tr('插入当前画板') : tr('添加为新画板');
    preview.innerHTML = `<div class="media-placeholder">${th('正在计算图表…')}</div>`;
    timer = window.setTimeout(
      async () => {
        try {
          if (!p.valid() || id !== revision) return;
          if (loaded !== source.value || !rows.length) {
            const result = await p.request({ kind: 'tablePaste', source: source.value });
            if (!result || id !== revision) return;
            reset = reset || result.data[0]?.length !== rows[0]?.length;
            rows = result.data;
            loaded = source.value;
            map(reset);
          } else if (reset || !axis.options.length) map(reset);
          const params = {
            kind: type,
            data: rows,
            header: check('header'),
            x: axis.value === '-1' ? null : Number(axis.value),
            series: selected(),
            title: val('chart-title'),
            xLabel: val('chart-xLabel'),
            yLabel: val('chart-yLabel'),
            palette: val('chart-palette'),
            legend: check('legend'),
            markers: check('markers'),
            values: check('values'),
          };
          const selectedOnly = !check('all');
          const columns = new Set(params.series);
          if (type !== 'box' && params.x != null) columns.add(params.x);
          const unused = (rows[0]?.length ?? 0) - columns.size;
          $('#chart-sharing').textContent =
            unused > 0
              ? selectedOnly
                ? tr('将省略未绘制的 {0} 列。', unused)
                : tr('当前会保留 {0} 列未绘制的数据。', unused)
              : '';
          const r = await p.request({ kind: 'chart', params, id: target?.id, current, selectedOnly });
          if (!r || revision !== id) return;
          const s = r.stats;
          const groups = s.groups
            ? `<details><summary>${th('箱线统计 · 四分位距的 1.5 倍')}</summary><table>
        <thead><tr>${[tr('列名'), tr('样本量'), tr('下须'), 'Q1', tr('中位数'), 'Q3', tr('上须'), tr('离群')].map((n) => `<th>${n}</th>`).join('')}</tr></thead><tbody>
        ${s.groups.map((g) => `<tr><td>${esc(g.name)}</td>${[g.n, g.lower, g.q1, g.median, g.q3, g.upper, g.outliers].map((num) => `<td>${print(num)}</td>`).join('')}</tr>`).join('')}</tbody></table></details>`
            : '';
          stats.innerHTML = `<p>${th('{0} 行 · {1} 列 · 值域 {2} 至 {3}{4}{5}', s.rows, s.series, print(s.min), print(s.max), s.missing ? tr(' · 缺失 {0} 项', s.missing) : '', type === 'line' && !s.numericX ? tr(' · 分类横轴，按行等距') : '')}</p>${groups}`;
          preview.innerHTML = image(r.preview);
          proposal = r;
          p.ok.disabled = false;
        } catch (e) {
          if (id === revision && p.alive()) {
            preview.innerHTML = `<div class="media-placeholder">${th('请核对数据与列选择')}</div>`;
            p.error(e);
          }
        }
      },
      instant ? 0 : 180,
    );
  }
  function resetLabels() {
    for (const key of ['title', 'xLabel', 'yLabel']) $<HTMLInputElement>('#chart-' + key).value = '';
  }
  async function load(choose: boolean) {
    const id = invalidate();
    try {
      if (choose) {
        const result = await p.request({ kind: 'tableOpen' });
        if (!p.valid() || id !== revision) return;
        if (!result) {
          update();
          return;
        }
        ticket = result.ticket;
        $<HTMLInputElement>('#chart-all').checked = false;
      }
      const data = (await window.sciMedia({
        ...p.token,
        ticket,
        kind: 'table',
        sheet: choose ? 0 : Number(sheet.value),
      })) as TableData;
      if (!p.valid() || id !== revision) return;
      sheet.hidden = data.names.length < 2;
      sheet.innerHTML = data.names.map((name, i) => `<option value="${i}">${esc(name)}</option>`).join('');
      sheet.value = String(data.sheet);
      rows = data.data;
      loaded = source.value = write(rows);
      $('#chart-note').textContent =
        (data.names[data.sheet] ?? tr('文本表格')) +
        ' · ' +
        rows.length +
        tr(' 行') +
        (data.formulas ? tr(' · 采用 {0} 个公式的缓存结果，未重新计算', data.formulas) : '');
      resetLabels();
      map(true);
      update(false, true);
    } catch (e) {
      if (id === revision && p.alive()) p.error(e);
    }
  }
  onDismiss(() => {
    clearTimeout(timer);
    if (ticket) post('mediaClose', { ticket });
  });
  $('#chart-open').onclick = () => void load(true);
  sheet.onchange = () => void load(false);
  $('#chart-sample').onclick = () => {
    sheet.hidden = true;
    source.value = sample;
    $('#chart-note').textContent = tr('当前为示例数据');
    resetLabels();
    update(true, true);
  };
  for (const b of $$<HTMLButtonElement>('#sci-chart .chart-kind button'))
    b.onclick = () => {
      for (const el of $$('#sci-chart .chart-kind button')) el.setAttribute('aria-pressed', String(el === b));
      update(false, true);
    };
  p.root.oninput = (e) => {
    if (e.target === sheet) return;
    if (e.target === source) {
      if (!old && loaded === sample) {
        for (const [key, label] of [
          ['title', tr('不同处理组的时间响应')],
          ['xLabel', tr('时间 (h)')],
          ['yLabel', tr('响应值')],
        ] as const) {
          const el = $<HTMLInputElement>('#chart-' + key);
          if (el.value === label) el.value = '';
        }
      }
      $('#chart-note').textContent = tr('已编辑表格副本，源文件保持不变。');
    }
    if (e.target === axis && axis.value !== '-1') {
      const column = buttons.querySelector<HTMLInputElement>(`input[value="${axis.value}"]`);
      if (column) column.checked = false;
    }
    if (e.target === $('#chart-header')) map(false);
    update();
  };
  p.ok.onclick = () => {
    if (!p.valid() || !proposal || p.ok.disabled) return;
    const r = proposal;
    dlg.close();
    if (r.ops) edit(r.ops, target ? tr('修改数据图表') : tr('插入数据图表'));
    else post('page', { ...p.token, id: p.token.pageId, kind: 'import', sheets: r.pages });
  };
  update(!target, true);
}
