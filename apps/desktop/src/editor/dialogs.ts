import { locale, localizedPaperPrompt, message, tr, th } from '../i18n.ts';
import type { CheckResult } from '../editor';
import { $, button, dlg, esc, icon } from './elements';
import { createPackStudio } from './packstudio';
import { pageLabel } from './workspace';
import {
  state,
  tip,
  current,
  paper,
  find,
  chosen,
  post,
  nodeTitle,
  candidate,
  objs,
  cancel,
  show,
} from './session';
import { review, reviewSlot } from './review';
import paperPrompt from './paper-prompt.txt?raw';
import drawingGuideZh from './drawing-guide.zh-CN.txt?raw';
import drawingGuideEn from './drawing-guide.en.txt?raw';
import structureZh from './structure-85.zh-CN.svg?url';
import structureEn from './structure-85.en.svg?url';

export let validation: CheckResult | null = null;

// Additional permissions are opt-in for each connection and are cleared on downgrade.
function capabilityRows() {
  const option=(key:string,label:string,note:string)=>
    `<label><input type="checkbox" data-capability="${key}"><span><b>${esc(label)}</b><small>${esc(note)}</small></span></label>`;
  return `<fieldset class="agent-permissions"><legend>${th('额外权限 · 默认关闭')}</legend>
    ${option('preview',tr('读取预览图'),tr('仅限授权图形和待审批的修改，不包含实验照片。'))}
    <div class="agent-write" hidden>
      ${option('create',tr('新建工程'),tr('可从空白画板或模板开始。当前图稿有未保存的修改时会停止。'))}
      ${option('save',tr('保存工程'),tr('保存所有画板。可更新当前绑定文件，首次保存由你选择文件夹。'))}
      ${option('export',tr('导出当前画板'),tr('包括未选中的图形和照片。只允许在指定文件夹中新建文件。'))}
    </div>
    <small class="agent-note">${th('选择「受限直改」可单独开启新建、保存和导出。')}</small>
  </fieldset>`;
}

function extraAccess(s: (typeof state.access)[number]) {
  const rights=s.permissions;
  if (!s.valid||!rights) return '';
  const labels=[rights.preview&&tr('读取预览图'),rights.create&&tr('新建工程'),rights.save&&tr('保存工程'),rights.export&&tr('导出当前画板')].filter(Boolean);
  if (!labels.length) return '';
  return `<div class="agent-granted"><b>${esc(labels.join(' · '))}</b>
    ${s.folderName ? `<small>${th('输出文件夹 · {0}',esc(s.folderName))}</small>`:''}
    ${rights.saveTarget==='changed' ? `<small class="warn">${th('保存位置已改变，请重新授权。')}</small>`:''}
  </div>`;
}

// Only static text goes into these prompts. No document data or connection
// details are needed to ask a question or sketch a figure in another app.
const guide = () => (locale() === 'zh-CN' ? drawingGuideZh : drawingGuideEn).trim();
const sample = () => tr('合成材料：传感器 A、B、C、D 依次提供第 1–6、7–13、14–19、20–25 项。全局分支读取第 1–25 项，局部分支复用第 14–25 项，两路特征拼接后输出。另有单次预测和评分表。');

export function copyDrawingGuide(example?: string) {
  const task = example === 'purpose'
    ? tr('画项目框架图。先在对话里讨论，不操作画布。')
    : example === 'sketch'
      ? tr('给审稿人展示算法创新。用一排 25 格标出共享项和两路汇合点。只看结构草图。')
      : '';
  const text = task ? [guide(), sample(), task].join('\n\n') : guide();
  post('copyPaperPrompt', { text, kind: 'drawing' });
}

function drawingGuidePanel() {
  return `<div class="card drawing-guide">
    <div class="spread"><b>${th('先看结构草图')}</b>${button('copyDrawingGuide', tr('复制绘图指引'), 'duplicate', 'secondary')}</div>
    <p>${th('把指引和需求发给你正在用的 AI。只讨论构图时无需启用桥接。')}</p>
    <details><summary>${th('查看指引')}</summary><pre id="drawing-guide" tabindex="0">${esc(guide())}</pre></details>
    <details class="drawing-prompts"><summary>${th('用同一份材料试两种问法')}</summary>
      <p>${esc(sample())}</p>
      <p>${th('选一个示例，粘贴到新对话。复制内容含指引和示例，不含当前图稿。')}</p>
      <div class="row">${button('copyDrawingGuide', tr('复制「画项目框架图」'), '', 'secondary', '', 'data-example="purpose"')}${button('copyDrawingGuide', tr('复制「突出算法创新」'), '', 'secondary', '', 'data-example="sketch"')}</div>
    </details>
    <details class="drawing-example"><summary>${th('预览 85 mm 单栏草图')}</summary>
      <img src="${esc(locale() === 'zh-CN' ? structureZh : structureEn)}" width="340" height="308"
        alt="${th('第 14–25 项由全局和局部两路共用，两路特征在拼接处汇合。')}">
      <p>${th('这是合成示例。展开预览不会改变当前图稿。新建后可改字、移动图例或调整连线。')}</p>
      ${button('structureSample', tr('用此示例新建图稿'), 'new', 'secondary')}
    </details>
  </div>`;
}

export function agents() {
  const ns = chosen();
  const description = ns.length
    ? tr(
        '仅限 {0} 个选中对象 · {1}',
        ns.length,
        ns
          .slice(0, 3)
          .map((n) => esc(nodeTitle(n)))
          .join('、'),
      )
    : objs().length
      ? tr('当前没有选区，无法改动已有图形')
      : tr('空白画板 · 允许新增对象');
  const included = [
    ns.some((n) => n.type === 'core.chart') ? tr('图表会提供工程内保存的整张表格。') : '',
    ns.some((n) => n.type === 'core.photo') ? tr('实验照片仅提供尺寸、位置和标注参数，不提供像素。') : '',
  ].join('');
  const pending = state.pending
    .map(
      (client) =>
        `<div class="card"><b>${th('{0} 请求连接', esc(client))}</b><small>${th('进程来源未验证 · {0}', esc(current().title))}</small><p>${description}</p>${included ? `<p class="warn">${included}</p>` : ''}<select class="agent-mode" aria-label="${th('访问方式')}"><option value="preview">${th('预览后确认')}</option>${ns.length ? `<option value="redraw">${th('局部重绘 · 可增删，逐次确认')}</option>` : ''}<option value="read">${th('只读')}</option><option value="apply">${th('受限直改')}</option></select>${capabilityRows()}<div class="row">${button('deny', tr('拒绝'), '', 'secondary', '', `data-client="${esc(client)}"`)}${button('allow', tr('允许本次连接'), '', 'primary', '', `data-client="${esc(client)}"`)}</div></div>`,
    )
    .join('');
  const access = state.access
    .map(
      (s) =>
        `<div class="card"><div class="spread"><b>${esc(s.client)}</b>${button('deny', tr('撤销授权'), '', 'padded danger', '', `data-client="${esc(s.client)}"`)}</div><p>${s.valid ? tr('{0} · {1} 项 · {2} 过期', { preview: tr('预览'), redraw: tr('局部重绘 · 逐次确认'), read: tr('只读'), apply: tr('受限直改') }[s.mode], s.ids.length, new Date(s.until).toLocaleTimeString(locale())) : tr('选区已变化，撤销后重新配对')}</p>${extraAccess(s)}</div>`,
    )
    .join('');
  const plans = state.proposals
    .map((p, index) => {
      const attr = `data-client="${esc(p.client)}" data-request="${esc(p.requestId)}"`;
      return `<div class="card"><b>${th('{0} · 修订 {1}', esc(p.client), p.revision)}</b><small>${th('{0} 项操作', p.ops.length)}</small>${reviewSlot(p, index)}${Object.values(
        p.summary,
      )
        .map(
          (x) =>
            `<p>${th('采样带共 {0} 格，其中 {1} 格浅色、{2} 格高亮', x.count, x.normal, x.highlight)}</p>`,
        )
        .join(
          '',
        )}<details><summary>${th('查看操作明细')}</summary><code>${esc(JSON.stringify(p.ops, null, 2))}</code></details><div class="row">${button('reject', tr('拒绝'), '', 'secondary', '', attr)}${button('approve', p.valid ? tr('应用修改') : tr('预览已过期'), '', 'primary', '', attr + ' disabled')}</div></div>`;
    })
    .join('');
  show(
    'agent',
    tr('外部 Agent'),
    `<div class="spread"><span class="row"><i class="statusDot ${state.enabled ? 'active' : ''}"></i>${th('本机桥接{0}', state.enabled ? tr('已启用') : tr('已关闭'))}</span>${state.enabled ? button('off', tr('断开全部连接'), '', 'secondary danger') : button('on', tr('启用本机桥接'), '', 'primary')}</div>
 ${pending + plans + access}<p class="note">${th('局部重绘需要逐次确认。授权绑定当前图稿和选区，30 分钟无写入后失效。外部客户端可能将内容发送给模型。插件管理仅限本机。')}</p>
 ${drawingGuidePanel()}
 <div class="block"><b>${th('MCP 客户端配置')}</b><code>${esc(state.cli)}<br>["mcp", "--stdio", "--lang", "${locale()}"]</code><p>${th('启用桥接后，在外部客户端调用 scidraw_context，或从同一终端运行 scidraw context --json。批准配对后重试。')}</p></div>`,
    button('doctor', tr('测试连接')) + button('copy', tr('复制配置'), 'duplicate', 'primary'),
  );
  review();
}

export const SciPackStudio = createPackStudio({
  button,
  tip,
  current,
  getState: () => state,
  show,
  esc,
  candidate,
  cancel,
  icon,
  dlg,
  post,
});
export function plugins() {
  const prompt = localizedPaperPrompt(paperPrompt);
  const requested = $<HTMLInputElement>('#paper-figures')?.value || '';
  const expanded =
    $<HTMLDetailsElement>('#paper-preview')?.open ?? (innerHeight >= 720 && !state.installed.length);
  show(
    'plugins',
    tr('本地插件'),
    SciPackStudio.launchButton() +
      `<section class="paper-assistant">
      <div class="spread"><b>${th('从论文制作模板')}</b>${button('copyPaperPrompt', tr('复制给 AI'), 'duplicate', 'secondary', tr('复制完整提示词给 AI'))}</div>
      <p>${th('将提示词和论文一起发给支持读图、生成文件的 AI。下载它返回的 .scidrawpack，点击下方「从文件安装」。')}</p>
      <label>${th('指定图号（选填）')}<input id="paper-figures" type="text" maxlength="120" value="${esc(requested)}" placeholder="${th('例如图 2b、图 4，留空分析全文')}" /></label>
      <details id="paper-preview" ${expanded ? 'open' : ''}>
        <summary>${th('查看完整提示词与打包示例')}</summary>
        <pre id="paper-prompt" tabindex="0"></pre>
      </details>
      <small>${th('仅复制提示词。SciDraw 不会上传论文或当前工程。')}</small>
    </section>
    <div class="spread"><b>${th('已安装的插件')}</b><small>${th('{0} 个', state.installed.length)}</small></div>
    ${state.installed.map((p) => `<div class="card"><div class="spread"><b>${esc(p.name)}</b>${button('remove', tr('卸载'), '', 'padded danger', '', `data-key="${esc(p.key)}"`)}</div><code>${esc(p.key)}</code><small>${esc(p.license)}</small></div>`).join('') || `<p>${th('还没有本地插件。可以先安装地学示例，体验参数化组件和可编辑模板。')}</p>`}`,
    button('demoPack', tr('安装地学示例')) +
      button('paperDemo', tr('安装论文示例')) +
      button('install', tr('从文件安装'), 'open', 'primary'),
  );
  const field = $<HTMLInputElement>('#paper-figures');
  const refresh = () => {
    const scope = field.value.trim();
    $('#problem').textContent = '';
    $('#paper-prompt').scrollTop = 0;
    $('#paper-prompt').textContent = (scope ? tr('本次只处理论文中的{0}。', scope) + '\n\n' : '') + prompt;
  };
  field.addEventListener('input', refresh);
  refresh();
}

export function updateExportOptions() {
  const png = $<HTMLSelectElement>('#format').value === 'png';
  const picker = $<HTMLSelectElement>('#ppi');
  const summary = $('#png-summary');
  const selected = validation?.png?.find((item) => item.ppi === +picker.value);
  picker.hidden = !png;
  summary.hidden = !png || !selected;
  if (png && selected) {
    summary.textContent = selected.allowed
      ? tr(
          '{0} × {1} px · RGBA 缓冲约 {2} MB',
          selected.width,
          selected.height,
          (selected.bytes / 1e6).toFixed(1),
        )
      : tr('此尺寸超过 4,000 万像素或单边 16,384 像素。请降低分辨率或切换 PDF、SVG。');
    summary.classList.toggle('warn', !selected.allowed);
  }
  $<HTMLButtonElement>('#dialog [data-action=write]').disabled = Boolean(
    validation?.issues.some((issue) => issue.severity === 'error') || (png && selected && !selected.allowed),
  );
}

export function checks(r: CheckResult) {
  validation = r;
  const b = paper(),
    bad = r.issues.some((i) => i.severity === 'error');
  const content =
    `<div class="spread"><b>${esc(pageLabel())} · ${b.widthMm} × ${b.heightMm} mm</b><small>${th('修订 {0}', r.revision)}</small></div>` +
    (r.issues.length
      ? `<div class="list">${r.issues.map((v) => `<div class="card"><b>${esc(message(v.message))}</b><small>${esc(message(v.suggestion))}</small>${find(v.objectId) ? button('locate', tr('定位 ') + esc(nodeTitle(find(v.objectId))), 'find', 'secondary', '', `data-id="${esc(v.objectId)}"`) : ''}</div>`).join('')}</div>`
      : `<div class="note positive">${th('✓ 几何、端口、画板边界与基本字号检查通过')}</div>`) +
    (r.export
      ? `<select id="format" aria-label="${th('文件格式')}"><option value="pdf">${th('PDF · 矢量文档')}</option><option value="svg">${th('SVG · 矢量图形')}</option><option value="png">${th('PNG · 位图')}</option></select><select hidden id="ppi" aria-label="${th('图像分辨率')}">${(r.png ?? [{ ppi: 600 }, { ppi: 300 }]).map((option) => `<option value="${option.ppi}">${option.ppi} ppi${'width' in option ? ` · ${option.width} × ${option.height} px${option.allowed ? '' : tr(' · 超限')}` : ''}</option>`).join('')}</select><p id="png-summary" aria-live="polite" hidden></p><p>${th('仅导出画板中的图形。PDF 保留普通文字，SVG 使用本机字体。请在投稿前核对字体和标注位置。')}</p>`
      : `<p>${th('基础检查不判断研究内容。请人工复核文字重叠、样式和期刊要求。')}</p>`);
  show(
    'check',
    r.export ? tr('导出图稿') : tr('图稿检查'),
    content + button('preflight', tr('按刊印尺寸检查'), 'workshop'),
    cancel() +
      button(
        r.export ? 'write' : 'export',
        r.export ? tr('选择位置并导出') : tr('导出图稿'),
        'export',
        'primary',
        '',
        bad ? 'disabled' : '',
      ),
  );
  if (r.export) {
    $<HTMLSelectElement>('#format').value = state.appPrefs.exportFormat;
    const picker = $<HTMLSelectElement>('#ppi');
    const preferred = String(state.appPrefs.pngPpi);
    if (Array.from(picker.options).some(option => option.value === preferred)) picker.value = preferred;
    updateExportOptions();
  }
}
