import type { Item } from './model';
import { $, esc, ib, button, icon } from './elements';
import { graphics } from './graphics';
import { SciArrange } from './arrange';
import { pageLabel } from './workspace';
import { Palette, lib } from './palette';
import { state, view, chosen, nodeTitle, current, find, paper, objs } from './session';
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
      [...objs()]
        .reverse()
        .map(
          (n) =>
            `<button class="layer ${state.selected.includes(n.id) ? 'on' : ''}" data-select="${n.id}">${icon(symbol(n), 16)}<span class="grow ellipsis">${esc(n.from ? '端口连线' : n.name)}</span>${n.locked || n.locks?.position ? icon('lock', 13) : ''}</button>`,
        )
        .join('') || '<p>画板为空</p>'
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
  return JSON.stringify([n.type, n.locks, Object.keys(n.params).sort()]);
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
      button('versions', '历史版本', 'recent') +
      `${state.proposals.length ? `<div>${button('agent', state.proposals.length + ' 项修改待确认', 'agent', 'primary')}</div>` : ''}
 <div class="spread"><b>修订 ${current().revision}</b><span>${ib('undo', '撤销', 'undo', false, !state.undo)}${ib('redo', '重做', 'redo', false, !state.redo)}</span></div>` +
      [...state.events]
        .reverse()
        .map((e) => {
          const k = Object.values(e.diff).flat().find(find);
          return `<div class="hist" ${k ? `data-select="${k}"` : ''}><div class="spread"><b>${esc(e.label)}</b><small>v${e.revision}</small></div><p>${esc(e.author)} · ${k ? esc(nodeTitle(find(k))) : '画板'}</p></div>`;
        })
        .join('') +
      (state.events.length ? '' : '<div><p>本次打开后还没有修改。</p></div>');
    return;
  }
  let html = '';
  if (!n) {
    html = `<div class="block"><div class="spread"><h3 class="ellipsis">${esc(pageLabel())}</h3>${ib('pages', '管理画板', 'pages')}</div>${row('宽度 · mm', field('widthMm', b.widthMm, '画板宽度', 'step=".1"'))}${row('高度 · mm', field('heightMm', b.heightMm, '画板高度', 'step=".1"'))}</div>
 <div class="block"><h3>图稿</h3><p>${current().nodes.length} 个对象 · ${current().edges.length} 条连线</p>${button('rename', '修改工程名称', 'edit')}${button('check', '检查图稿', 'check')}</div>
 <div><p>点选画板中的图形以修改属性。按住 Shift 点选多个对象。</p></div>`;
  } else if (ns.length > 1) {
    html = `<div class="block"><h3>已选 ${ns.length} 个对象</h3><div id="arrange-panel"></div>${button('duplicate', '复制对象', 'duplicate')}${button('delete', '删除选中项', 'trash', 'secondary danger')}</div>`;
  } else {
    const def = lib(n.type),
      missing = n.snapshot && def?.digest !== n.snapshot.digest;
    const locked = n.locked || n.locks?.position,
      disabled = n.locks?.params || missing ? 'disabled' : '',
      styleOff = n.locks?.style || missing ? 'disabled' : '';
    html = `<div class="titlebox"><div class="symbol">${icon(symbol(n), 21)}</div><div class="grow"><div class="ellipsis"><b>${esc(nodeTitle(n))}</b></div><small class="ellipsis">${esc(n.from ? '正交路径' : def?.source || (missing ? '已保存快照' : n.type))}</small></div>${n.from ? '' : ib('renameNode', '重命名对象', 'edit')}</div>`;
    if (missing)
      html += `<div><p class="warn">原插件未安装，正在使用已保存的快照。重新安装相同版本可恢复参数编辑。</p></div>`;
    if (n.from) {
      html += `<div class="block"><h3>连接路径</h3><p>${esc(find(n.from[0])?.name)} → ${esc(find(n.to[0])?.name)}</p>${chk('position', '固定整条连线', n.locked)}<p>${n.points.length ? '手动折点 · ' + n.points.length : '自动布线'}。拖动线段可添加折点。</p>${n.points.map(([x, y], i) => `<div class="twocol">${pair('x' + i, x, locked ? 'disabled' : '')}${pair('y' + i, y, locked ? 'disabled' : '')}</div>`).join('')}${button('bend', '添加折点', 'plus', 'secondary', '', locked ? 'disabled' : '')}${button('route', '恢复自动布线', 'connect', 'secondary', '', !n.points.length || locked ? 'disabled' : '')}</div>`;
    } else {
      const p = n.params,
        s = n.overrides;
      let fields = '';
      if ('count' in p) {
        const { count, highlight } = p;
        const preview = graphics('art.strip', n)!;
        fields = `${row('总格数', field('count', count, '总格数', disabled))}${row('末端高亮数', field('highlight', highlight, '末端高亮数', disabled))}${row('普通格数', `<span class="derived" id="normal">${preview.normal}</span>`)}
 <div class="stripmini">${stripMarkup(preview.colors)}</div><small class="summary">普通格数由总格数减去高亮数得到</small>`;
      }
      if (n.type === 'core.matrix')
        fields = (
          [
            ['layers', '层数'],
            ['rows', '展示行数'],
            ['columns', '展示列数'],
          ] as const
        )
          .map(([k, l]) => row(l, field(k, p[k], l, disabled)))
          .join('');
      if ('text' in p || 'title' in p) {
        const k = 'text' in p ? 'text' : 'title';
        fields =
          `<label>${n.type === 'core.math' ? 'TeX 源式' : '文字内容'}<input style="margin-top:7px" data-field="${k}" value="${esc(p[k])}" ${disabled}></label>` +
          (n.type === 'core.math' ? '<small>支持上下标、常用希腊字母及 \\frac{a}{b}</small>' : '');
      }
      if (n.type === 'core.math') {
        if (p.tex) fields = `<p class="tex-label">${esc(p.text)}</p>`;
        fields += button('editEquation', '编辑 LaTeX 公式', 'math', 'secondary', '', disabled);
      }
      if (n.type === 'core.photo')
        fields += button('editPhoto', '比例尺、放大与标注', 'photo', 'secondary', '', disabled);
      if (n.type === 'core.chart')
        fields += button('editChart', '编辑数据与图表', 'chart', 'secondary', '', disabled);
      if (n.type === 'core.operator')
        fields += row('输入端口', field('inputCount', p.inputCount, '输入端口', disabled));
      if (fields)
        html += `<div class="block"><div class="spread"><h3>组件参数</h3>${button('lockParams', '', n.locks.params ? 'lock' : 'unlock', 'small' + (n.locks.params ? ' on' : ''), n.locks.params ? '解锁参数' : '锁定参数')}</div>${fields}</div>`;
      const { x, y, w, h } = n.frameMm,
        off = locked ? 'disabled' : '',
        fixed = locked || n.snapshot ? 'disabled' : '';
      html += `<div class="block"><div class="spread"><h3>位置与尺寸</h3><small>mm</small></div><div class="twocol">${pair('x', x, off)}${pair('y', y, off)}${pair('w', w, fixed)}${pair('h', h, fixed)}</div>${chk('position', '固定位置和尺寸', locked)}</div>`;
      const isText = ['core.text', 'core.math'].includes(n.type),
        key = isText ? 'ink' : n.type === 'core.vector' && !p.stroke ? 'fill' : 'accent',
        base =
          s[key] ||
          (isText ? G.ink : n.type === 'core.photo' ? (p.tone === 'light' ? '#FFFFFF' : '#121923') : G.blue);
      const colors = [G.blue, '#267F76', '#BE673E', '#7654AD', '#AA476B', G.ink, '#15191F'];
      if (n.type === 'core.photo') colors.push('#FFFFFF', '#121923');
      if (!missing && def?.kind !== 'illustration')
        html += `<div class="block"><div class="spread"><h3>外观</h3>${button('lockStyle', '', n.locks.style ? 'lock' : 'unlock', 'small' + (n.locks.style ? ' on' : ''), '锁定或解锁外观')}</div><h4>${isText ? '文字颜色' : key === 'fill' ? '填充色' : n.type === 'core.photo' ? '箭头与选框颜色' : '强调色'}</h4><div class="colors">${colors.map((c) => `<button title="${c}" data-color="${c}" data-key="${key}" class="${c === base ? 'active' : ''}" style="background:${c}" ${styleOff}></button>`).join('')}</div>${isText || 'title' in p || n.type === 'core.strip' || n.type === 'core.photo' ? row('字号 · pt', field('size', s.size || (n.type === 'core.photo' ? 8.5 : 8), '字号', 'step=".5" ' + styleOff)) : ''}</div>`;
    }
    html += `<div class="actionicons">${n.from ? '' : button('duplicate', '复制', 'duplicate', 'padded')}${button('delete', '删除', 'trash', 'padded danger')}</div>`;
  }
  if (ns.length)
    html += `<div class="block sci-actions">
      <div class="sci-style-pair">${button('brush', '格式刷', 'brush', 'secondary', '选择格式来源后按 B，点击目标应用')}${button('appearance', '设置外观', 'edit')}</div>
      ${ns.length > 1 ? button('boolean', '图形布尔运算', 'boolean') + button('panels', '多图组合', 'grid') : ''}${button('palette', '科研配色', 'palette')}${SciPackStudio.launchButton()}</div>`;
  else
    html += `<div class="block sci-actions">${button('journal', '期刊尺寸', 'pages')}${button('workshop', '科研工具', 'workshop')}</div>`;
  el.innerHTML = html;
  if (key && el.firstElementChild) form = { key, root: el.firstElementChild };
  if (el.querySelector('#arrange-panel')) SciArrange.render();
}

export function stripMarkup(colors: string[]) {
  return colors.map((color) => `<i style="background:${esc(color)}"></i>`).join('');
}
