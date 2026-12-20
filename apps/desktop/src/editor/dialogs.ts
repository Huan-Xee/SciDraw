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
import PaperPrompt from './paper-prompt.txt?raw';

export let validation: CheckResult | null = null;

export function agents() {
  const ns = chosen();
  const description = ns.length
    ? `仅限 ${ns.length} 个选中对象 · ${ns
        .slice(0, 3)
        .map((n) => esc(nodeTitle(n)))
        .join('、')}`
    : objs().length
      ? '当前没有选区，无法改动已有图形'
      : '空白画板 · 允许新增对象';
  const included = [
    ns.some((n) => n.type === 'core.chart') ? '图表会提供工程内保存的整张表格。' : '',
    ns.some((n) => n.type === 'core.photo') ? '实验照片仅提供尺寸、位置和标注参数，不提供像素。' : '',
  ].join('');
  const pending = state.pending
    .map(
      (client) =>
        `<div class="card"><b>${esc(client)} 请求连接</b><small>进程来源未验证 · ${esc(current().title)}</small><p>${description}</p>${included ? `<p class="warn">${included}</p>` : ''}<select aria-label="访问方式"><option value="preview">预览后确认</option>${ns.length ? '<option value="redraw">局部重绘 · 可增删，逐次确认</option>' : ''}<option value="read">只读</option><option value="apply">受限直改</option></select><div class="row">${button('deny', '拒绝', '', 'secondary', '', `data-client="${esc(client)}"`)}${button('allow', '允许本次连接', '', 'primary', '', `data-client="${esc(client)}"`)}</div></div>`,
    )
    .join('');
  const access = state.access
    .map(
      (s) =>
        `<div class="card"><div class="spread"><b>${esc(s.client)}</b>${button('deny', '撤销授权', '', 'padded danger', '', `data-client="${esc(s.client)}"`)}</div><p>${s.valid ? `${{ preview: '预览', redraw: '局部重绘 · 逐次确认', read: '只读', apply: '受限直改' }[s.mode]} · ${s.ids.length} 项 · ${new Date(s.until).toLocaleTimeString()} 过期` : '选区已变化，撤销后重新配对'}</p></div>`,
    )
    .join('');
  const plans = state.proposals
    .map((p, index) => {
      const attr = `data-client="${esc(p.client)}" data-request="${esc(p.requestId)}"`;
      return `<div class="card"><b>${esc(p.client)} · 修订 ${p.revision}</b><small>${p.ops.length} 项操作</small>${reviewSlot(p, index)}${Object.values(
        p.summary,
      )
        .map(
          (x) =>
            '<p>采样带共 ' + x.count + ' 格，其中 ' + x.normal + ' 格浅色、' + x.highlight + ' 格高亮</p>',
        )
        .join(
          '',
        )}<details><summary>查看操作明细</summary><code>${esc(JSON.stringify(p.ops, null, 2))}</code></details><div class="row">${button('reject', '拒绝', '', 'secondary', '', attr)}${button('approve', p.valid ? '应用修改' : '预览已过期', '', 'primary', '', attr + ' disabled')}</div></div>`;
    })
    .join('');
  show(
    'agent',
    '外部 Agent',
    `<div class="spread"><span class="row"><i class="statusDot ${state.enabled ? 'active' : ''}"></i>本机桥接${state.enabled ? '已启用' : '已关闭'}</span>${state.enabled ? button('off', '断开全部连接', '', 'secondary danger') : button('on', '启用本机桥接', '', 'primary')}</div>
 ${pending + plans + access}<p class="note">局部重绘可在当前画板新增分支、修改或移除选中对象，需逐次确认。授权绑定当前图稿与选区，30 分钟无写入后失效。外部客户端可能将读取的内容发送给模型。保存、导出和插件管理仅限本机操作。</p>
 <div class="block"><b>MCP 客户端配置</b><code>${esc(state.cli)}<br>["mcp", "--stdio"]</code><p>启用桥接后，在外部客户端调用 scidraw_context，或从同一终端运行 scidraw context --json。批准配对后重试。</p></div>`,
    button('doctor', '测试连接') + button('copy', '复制配置', 'duplicate', 'primary'),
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
  const requested = $<HTMLInputElement>('#paper-figures')?.value || '';
  const expanded =
    $<HTMLDetailsElement>('#paper-preview')?.open ?? (innerHeight >= 720 && !state.installed.length);
  show(
    'plugins',
    '本地插件',
    SciPackStudio.launchButton() +
      `<section class="paper-assistant">
      <div class="spread"><b>从论文制作模板</b>${button('copyPaperPrompt', '复制给 AI', 'duplicate', 'secondary', '复制完整提示词给 AI')}</div>
      <p>将提示词和论文一起发给支持读图、生成文件的 AI。下载它返回的 .scidrawpack，点击下方「从文件安装」。</p>
      <label>指定图号（选填）<input id="paper-figures" type="text" maxlength="120" value="${esc(requested)}" placeholder="例如图 2b、图 4，留空分析全文" /></label>
      <details id="paper-preview" ${expanded ? 'open' : ''}>
        <summary>查看完整提示词与打包示例</summary>
        <pre id="paper-prompt" tabindex="0"></pre>
      </details>
      <small>仅复制提示词。SciDraw 不会上传论文或当前工程。</small>
    </section>
    <div class="spread"><b>已安装的插件</b><small>${state.installed.length} 个</small></div>
    ${state.installed.map((p) => `<div class="card"><div class="spread"><b>${esc(p.name)}</b>${button('remove', '卸载', '', 'padded danger', '', `data-key="${esc(p.key)}"`)}</div><code>${esc(p.key)}</code><small>${esc(p.license)}</small></div>`).join('') || '<p>还没有本地插件。可以先安装地学示例，体验参数化组件和可编辑模板。</p>'}`,
    button('demoPack', '安装地学示例') +
      button('paperDemo', '安装论文示例') +
      button('install', '从文件安装', 'open', 'primary'),
  );
  const field = $<HTMLInputElement>('#paper-figures');
  const refresh = () => {
    const scope = field.value.trim();
    $('#problem').textContent = '';
    $('#paper-prompt').scrollTop = 0;
    $('#paper-prompt').textContent = (scope ? '本次只处理论文中的' + scope + '。\n\n' : '') + PaperPrompt;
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
      ? `${selected.width} × ${selected.height} px · RGBA 缓冲约 ${(selected.bytes / 1e6).toFixed(1)} MB`
      : '此尺寸超过 4,000 万像素或单边 16,384 像素。请降低分辨率或切换 PDF、SVG。';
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
    `<div class="spread"><b>${esc(pageLabel())} · ${b.widthMm} × ${b.heightMm} mm</b><small>修订 ${r.revision}</small></div>` +
    (r.issues.length
      ? `<div class="list">${r.issues.map((v) => `<div class="card"><b>${esc(v.message)}</b><small>${esc(v.suggestion)}</small>${find(v.objectId) ? button('locate', '定位 ' + esc(nodeTitle(find(v.objectId))), 'find', 'secondary', '', `data-id="${esc(v.objectId)}"`) : ''}</div>`).join('')}</div>`
      : '<div class="note positive">✓ 几何、端口、画板边界与基本字号检查通过</div>') +
    (r.export
      ? `<select id="format" aria-label="文件格式"><option value="pdf">PDF · 矢量文档</option><option value="svg">SVG · 矢量图形</option><option value="png">PNG · 位图</option></select><select hidden id="ppi" aria-label="图像分辨率">${(r.png ?? [{ ppi: 600 }, { ppi: 300 }]).map((option) => `<option value="${option.ppi}">${option.ppi} ppi${'width' in option ? ` · ${option.width} × ${option.height} px${option.allowed ? '' : ' · 超限'}` : ''}</option>`).join('')}</select><p id="png-summary" aria-live="polite" hidden></p><p>仅导出画板中的图形。PDF 保留普通文字，SVG 使用本机字体。请在投稿前核对字体和标注位置。</p>`
      : '<p>基础检查不判断研究内容。请人工复核文字重叠、样式和期刊要求。</p>');
  show(
    'check',
    r.export ? '导出图稿' : '图稿检查',
    content + button('preflight', '按刊印尺寸检查', 'workshop'),
    cancel() +
      button(
        r.export ? 'write' : 'export',
        r.export ? '选择位置并导出' : '导出图稿',
        'export',
        'primary',
        '',
        bad ? 'disabled' : '',
      ),
  );
}
