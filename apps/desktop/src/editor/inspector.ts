import { languages, message, tr, th } from '../i18n.ts';
import type { Item } from './model';
import { $, esc, ib, button, icon } from './elements';
import { graphics } from './graphics';
import { vertexCandidate } from './vertices';
import { SciArrange } from './arrange';
import { pageLabel } from './workspace';
import { Palette, lib, sourceLabel } from './palette';
import { state, view, chosen, nodeTitle, current, find, paper } from './session';
import { SciPackStudio } from './dialogs';

const kind = (n: Item) => (n.from ? 'connect' : (n.type.split('.')[1] ?? 'grid'));
const symbol = (n: Item) => (n.snapshot ? (n.params.count ? 'strip' : 'plugin') : kind(n));
const G = { ink: graphics('ink'), blue: graphics('blue') };
export function library() {
  const el = $('#left section'),
    scroll = el.scrollTop;
  if (view.slot === 'layers') {
    Palette.hide();
    el.innerHTML = `<h3>${esc(pageLabel())}</h3><div class="layers">${
      [...current().edges, ...current().order.map((key) => find(key)!)]
        .reverse()
        .map(
          (n) =>
            `<button class="layer ${state.selected.includes(n.id) ? 'on' : ''}" data-select="${n.id}">${icon(symbol(n), 16)}<span class="grow ellipsis">${esc(n.from ? tr('端口连线') : n.name)}</span>${n.locked || n.locks?.position ? icon('lock', 13) : ''}</button>`,
        )
        .join('') || `<p>${th('画板为空')}</p>`
    }</div>`;
    el.scrollTop = scroll;
  } else Palette.show();
}
function field(k: string, v: unknown, label: string, options = '') {
  return `<input data-field="${k}" type="number" aria-label="${esc(label)}" value="${esc(v)}" ${options}>`;
}
const row = (label: string, input: string) => `<label class="param"><span>${label}</span>${input}</label>`;
const chk = (k: string, label: string, flag?: boolean) =>
  `<label class="checkrow"><input type="checkbox" ${flag ? 'checked' : ''} data-lock="${k}">${label}</label>`;
const pair = (k: string, v: number, extra = '') =>
  `<label class="box">${k.toUpperCase()}${field(k, v, k, 'step=".1" ' + extra)}</label>`;
// Reusing native text fields avoids rebuilding the accessibility tree and all
// action icons every time a neighbouring label is selected. A changed form,
// lock state or panel takes the normal rendering path.
let form: { key: string; root: Element } | undefined;
function reusable(n: Item | undefined, count: number) {
  if (count !== 1 || !n || n.from || n.snapshot || !['core.text', 'core.block'].includes(n.type)) return '';
  return JSON.stringify([n.type, n.locks, n.lockAspect, Object.keys(n.params).sort()]);
}
function updateForm(el: HTMLElement, n: Extract<Item, { frameMm: unknown }>) {
  const fields: Record<string, unknown> = { ...n.params, ...n.frameMm, size: n.overrides.size || 8 };
  for (const input of el.querySelectorAll<HTMLInputElement>('input[data-field]')) {
    const value = String(fields[input.dataset.field!]);
    if (input.value !== value) input.value = value;
    if (input.defaultValue !== value) input.defaultValue = value;
  }
  const title = el.querySelector('.titlebox .ellipsis b');
  if (title && title.textContent !== n.name) title.textContent = n.name;
  const text = n.type === 'core.text';
  const selected = text ? n.overrides.ink || G.ink : n.overrides.accent || G.blue;
  for (const btn of el.querySelectorAll<HTMLElement>('[data-color]')) {
    btn.classList.toggle('active', btn.dataset.color === selected);
  }
}
export function inspector(selectionOnly = false) {
  const el = $('#right section'),
    ns = chosen(),
    n = ns[0],
    b = paper();
  const key = view.panel === 'history' ? '' : reusable(n, ns.length);
  if (
    selectionOnly &&
    key &&
    n &&
    !n.from &&
    form?.key === key &&
    form.root === el.firstElementChild &&
    !el.contains(document.activeElement)
  ) {
    updateForm(el, n);
    return;
  }
  form = undefined;
  if (view.panel === 'history') {
    el.innerHTML =
      button('versions', tr('历史版本'), 'recent') +
      `${state.proposals.length ? `<div>${button('agent', tr('{0} 项修改待确认', state.proposals.length), 'agent', 'primary')}</div>` : ''}
 <div class="spread"><b>${th('修订 {0}', current().revision)}</b><span>${ib('undo', tr('撤销'), 'undo', false, !state.undo)}${ib('redo', tr('重做'), 'redo', false, !state.redo)}</span></div>` +
      [...state.events]
        .reverse()
        .map((e) => {
          const k = Object.values(e.diff).flat().find(find);
          return `<div class="hist" ${k ? `data-select="${k}"` : ''}><div class="spread"><b>${esc(message(e.label))}</b><small>v${e.revision}</small></div><p>${esc(e.author)} · ${k ? esc(nodeTitle(find(k))) : tr('画板')}</p></div>`;
        })
        .join('') +
      (state.events.length ? '' : `<div><p>${th('本次打开后还没有修改。')}</p></div>`);
    return;
  }
  let html = '';
  if (!n) {
    html = `<div class="block"><div class="spread"><h3 class="ellipsis">${esc(pageLabel())}</h3>${ib('pages', tr('管理画板'), 'pages')}</div>${row(tr('宽度 · mm'), field('widthMm', b.widthMm, tr('画板宽度'), 'step=".1"'))}${row(tr('高度 · mm'), field('heightMm', b.heightMm, tr('画板高度'), 'step=".1"'))}</div>
 <div class="block"><h3>${th('图稿')}</h3><p>${th('{0} 个对象 · {1} 条连线', current().nodes.length, current().edges.length)}</p>${button('rename', tr('修改工程名称'), 'edit')}${button('check', tr('检查图稿'), 'check')}</div>
 <div><p>${th('点选画板中的图形以修改属性。按住 Shift 点选多个对象。')}</p></div>`;
  } else if (ns.length > 1) {
    html = `<div class="block"><h3>${th('已选 {0} 个对象', ns.length)}</h3><div id="arrange-panel"></div>${button('duplicate', tr('复制对象'), 'duplicate')}${button('delete', tr('删除选中项'), 'trash', 'secondary danger')}</div>`;
  } else {
    const def = lib(n.type),
      missing = n.snapshot && def?.digest !== n.snapshot.digest;
    const locked = n.locked || n.locks?.position,
      disabled = n.locks?.params || missing ? 'disabled' : '',
      styleOff = n.locks?.style || missing ? 'disabled' : '';
    html = `<div class="titlebox"><div class="symbol">${icon(symbol(n), 21)}</div><div class="grow"><div class="ellipsis"><b>${esc(nodeTitle(n))}</b></div><small class="ellipsis">${esc(n.from ? tr('正交路径') : (def?.source && (def.type.startsWith('core.') ? sourceLabel(def.source) : def.source)) || (missing ? tr('已保存快照') : n.type))}</small></div>${n.from ? '' : ib('renameNode', tr('重命名对象'), 'edit')}</div>`;
    if (missing)
      html += `<div><p class="warn">${th('原插件未安装，正在使用已保存的快照。重新安装相同版本可恢复参数编辑。')}</p></div>`;
    if (n.from) {
      html += `<div class="block"><h3>${th('连接路径')}</h3><p>${esc(find(n.from[0])?.name)} → ${esc(find(n.to[0])?.name)}</p>${chk('position', tr('固定整条连线'), n.locked)}<p>${th('{0}。拖动线段可添加折点。', n.points.length ? tr('手动折点 · ') + n.points.length : tr('自动布线'))}</p>${n.points.map(([x, y], i) => `<div class="twocol">${pair('x' + i, x, locked ? 'disabled' : '')}${pair('y' + i, y, locked ? 'disabled' : '')}</div>`).join('')}${button('bend', tr('添加折点'), 'plus', 'secondary', '', locked ? 'disabled' : '')}${button('route', tr('恢复自动布线'), 'connect', 'secondary', '', !n.points.length || locked ? 'disabled' : '')}</div>`;
    } else {
      const p = n.params,
        s = n.overrides;
      let fields = '';
      if ('count' in p) {
        const { count, highlight } = p;
        const preview = graphics('art.strip', n)!;
        fields = `${row(tr('总格数'), field('count', count, tr('总格数'), disabled))}${row(tr('末端高亮数'), field('highlight', highlight, tr('末端高亮数'), disabled))}${row(tr('普通格数'), `<span class="derived" id="normal">${preview.normal}</span>`)}
 <div class="stripmini">${stripMarkup(preview.colors)}</div><small class="summary">${th('普通格数由总格数减去高亮数得到')}</small>`;
        if (n.type === 'core.strip') {
          const code = p.labelLocale ?? 'zh-CN';
          const options = Object.entries(languages)
            .map(
              ([id, label]) =>
                `<option lang="${id}" value="${id}" ${id === code ? 'selected' : ''}>${label}</option>`,
            )
            .join('');
          fields += row(th('标注语言'), `<select data-field="labelLocale" ${disabled}>${options}</select>`);
        }
      }
      if (n.type === 'core.matrix')
        fields = (
          [
            ['layers', tr('层数')],
            ['rows', tr('展示行数')],
            ['columns', tr('展示列数')],
          ] as const
        )
          .map(([k, l]) => row(l, field(k, p[k], l, disabled)))
          .join('');
      if ('text' in p || 'title' in p) {
        const k = 'text' in p ? 'text' : 'title';
        fields =
          `<label>${n.type === 'core.math' ? tr('TeX 源式') : tr('文字内容')}<input style="margin-top:7px" data-field="${k}" value="${esc(p[k])}" ${disabled}></label>` +
          (n.type === 'core.math' ? `<small>${th('支持上下标、常用希腊字母及 \\frac{a}{b}')}</small>` : '');
      }
      if (n.type === 'core.math') {
        if (p.tex) fields = `<p class="tex-label">${esc(p.text)}</p>`;
        fields += button('editEquation', tr('编辑 LaTeX 公式'), 'math', 'secondary', '', disabled);
      }
      if (n.type === 'core.photo')
        fields += button('editPhoto', tr('比例尺、放大与标注'), 'photo', 'secondary', '', disabled);
      if (n.type === 'core.chart')
        fields += button('editChart', tr('编辑数据与图表'), 'chart', 'secondary', '', disabled);
      if (n.type === 'core.operator')
        fields += row(tr('输入端口'), field('inputCount', p.inputCount, tr('输入端口'), disabled));
      if (fields)
        html += `<div class="block"><div class="spread"><h3>${th('组件参数')}</h3>${button('lockParams', '', n.locks.params ? 'lock' : 'unlock', 'small' + (n.locks.params ? ' on' : ''), n.locks.params ? tr('解锁参数') : tr('锁定参数'))}</div>${fields}</div>`;
      const { x, y, w, h } = n.frameMm,
        off = locked ? 'disabled' : '',
        fixed = locked || n.snapshot ? 'disabled' : '';
      html += `<div class="block"><div class="spread"><h3>${th('位置与尺寸')}</h3><small>mm</small></div><div class="twocol">${pair('x', x, off)}${pair('y', y, off)}${pair('w', w, fixed)}${pair('h', h, fixed)}</div>${n.snapshot ? '' : `<label class="checkrow ratio-option"><input type="checkbox" data-aspect-lock ${graphics('constrained', n) ? 'checked' : ''} ${fixed}/>${th('锁定宽高比')}</label>`}${chk('position', tr('固定位置和尺寸'), locked)}</div>`;
      if (vertexCandidate(n))
        html += `<div class="vertex-launch">${button('vertices', tr('编辑顶点'), 'vertices', 'secondary', '', locked || n.locks.params || n.locks.style ? 'disabled' : '')}</div>`;
      const isText = ['core.text', 'core.math'].includes(n.type),
        key = isText ? 'ink' : n.type === 'core.vector' && !p.stroke ? 'fill' : 'accent',
        base =
          s[key] ||
          (isText ? G.ink : n.type === 'core.photo' ? (p.tone === 'light' ? '#FFFFFF' : '#121923') : G.blue);
      const colors = [G.blue, '#267F76', '#BE673E', '#7654AD', '#AA476B', G.ink, '#15191F'];
      if (n.type === 'core.photo') colors.push('#FFFFFF', '#121923');
      if (!missing && def?.kind !== 'illustration')
        html += `<div class="block"><div class="spread"><h3>${th('外观')}</h3>${button('lockStyle', '', n.locks.style ? 'lock' : 'unlock', 'small' + (n.locks.style ? ' on' : ''), tr('锁定或解锁外观'))}</div><h4>${isText ? tr('文字颜色') : key === 'fill' ? tr('填充色') : n.type === 'core.photo' ? tr('箭头与选框颜色') : tr('强调色')}</h4><div class="colors">${colors.map((c) => `<button title="${c}" data-color="${c}" data-key="${key}" class="${c === base ? 'active' : ''}" style="background:${c}" ${styleOff}></button>`).join('')}</div>${isText || 'title' in p || n.type === 'core.strip' || n.type === 'core.photo' ? row(tr('字号 · pt'), field('size', s.size || (n.type === 'core.photo' ? 8.5 : 8), tr('字号'), 'step=".5" ' + styleOff)) : ''}</div>`;
    }
    html += `<div class="actionicons">${n.from ? '' : button('duplicate', tr('复制'), 'duplicate', 'padded')}${button('delete', tr('删除'), 'trash', 'padded danger')}</div>`;
  }
  if (ns.length)
    html += `<div class="block sci-actions">
      <div class="sci-style-pair">${button('brush', tr('格式刷'), 'brush', 'secondary', tr('选中格式来源后启用格式刷，点击目标应用'))}${button('appearance', tr('设置外观'), 'edit')}</div>
      ${ns.length > 1 ? button('boolean', tr('图形布尔运算'), 'boolean') + button('panels', tr('多图组合'), 'grid') : ''}${button('palette', tr('科研配色'), 'palette')}${SciPackStudio.launchButton()}</div>`;
  else
    html += `<div class="block sci-actions">${button('journal', tr('期刊尺寸'), 'pages')}${button('workshop', tr('科研工具'), 'workshop')}</div>`;
  el.innerHTML = html;
  if (key && el.firstElementChild) form = { key, root: el.firstElementChild };
  if (el.querySelector('#arrange-panel')) SciArrange.render();
}

export function stripMarkup(colors: string[]) {
  return colors.map((color) => `<i style="background:${esc(color)}"></i>`).join('');
}
