import { message, locale, tr, th } from '../i18n.ts';
import type { Panels } from '../editor';
import { $, $$, button, desk, dlg, esc, icon } from './elements';
import { chosen, current, edit, find, nodeTitle, post, show, state, tip, view } from './session';
import { pageName } from './workspace';
import { SciArrange } from './arrange';
import {
  accept,
  field,
  image,
  live,
  number,
  panel,
  val,
  workshop,
  type BrushStyle,
  type Sheet,
  type Version,
} from './panel';

// Uses the same revision guard and Rust-rendered previews as the journal tools.
export function createComposition(setTool: (tool: Panels['tool']) => void) {
  const options = (pairs: [string | number, string][]) =>
    pairs.map(([v, t]) => `<option value="${esc(v)}">${esc(t)}</option>`).join('');
  const warning = (title: string, description: string) =>
    show('contextHelp', title, `<p>${esc(description)}</p>`, button('close', tr('返回画板'), '', 'primary'));
  let copied: BrushStyle | null = null,
    generation = 0;
  const hint = (label: string) => {
    $('#hint').hidden = false;
    $('#hint').textContent = label;
  };
  const brushHint = () => tr('点击图形套用格式 · 按住 Shift 连续使用 · Esc 退出');
  async function sample(id: string) {
    const token = {
      documentId: current().documentId,
      revision: current().revision,
      pageId: state.activePage,
    };
    const style = await workshop(token, { kind: 'styleSample', id });
    if (
      current().documentId !== token.documentId ||
      current().revision !== token.revision ||
      state.activePage !== token.pageId
    )
      throw Error(tr('样式来源已变化，请重新选择。'));
    return style;
  }
  async function copy(id: string | undefined, paint = false) {
    const run = ++generation;
    try {
      if (!id) throw Error(tr('请先选中一个格式来源。'));
      const style = await sample(id);
      if (run !== generation) return;
      copied = style;
      if (paint) {
        setTool('brush');
        hint(brushHint());
        desk.focus();
      } else tip(tr('已复制样式，选中目标后按 ⌥⌘V 应用'));
    } catch (e) {
      if (run === generation) tip(e instanceof Error ? e.message : String(e), true);
    }
  }
  function start() {
    if (dlg.open) dlg.close();
    if (view.tool === 'brush') {
      setTool('pointer');
      return;
    }
    if (state.selected.length === 1) return copy(state.selected[0], true);
    copied = null;
    setTool('brush');
    hint(tr('先点选一个格式来源，再点选目标 · Esc 退出'));
    desk.focus();
  }
  function paste(ids: string[]) {
    if (!copied) return tip(tr('请先复制一个图形的格式。'), true);
    if (!ids.length) return tip(tr('请先选中格式目标。'), true);
    edit([{ op: 'style.brush', ids, style: copied }], '粘贴格式');
  }
  function paint(key: string | undefined | null, repeat: boolean) {
    if (!key) {
      setTool('pointer');
      return;
    }
    if (!copied) {
      copy(key, true);
      return;
    }
    const targets = SciArrange.expand(current(), [key]);
    paste(targets);
    if (!repeat) setTool('pointer');
  }
  function appearance() {
    const ids = [...state.selected];
    const first = ids[0];
    if (!first) return warning(tr('设置外观'), tr('先选择图形、文字或连线。'));
    const names: Record<keyof BrushStyle, string> = {
      strokePt: tr('线宽 · pt'),
      size: tr('字号 · pt'),
      weight: tr('字重'),
      fill: tr('填充'),
      ink: tr('文字'),
      accent: tr('强调 / 描边'),
    };
    const p = panel(
      'appearance',
      tr('设置外观'),
      `<p>${ids.length === 1 ? esc(nodeTitle(find(first))) : tr('取第一个可用对象的样式，修改或勾选要同步的项目。锁定对象及不适用的属性会跳过。')}</p><div id="style-fields" class="sci-cols"></div><div id="sci-result"></div>`,
      tr('应用样式'),
    );
    p.request({ kind: 'styleSample', id: ids.find((id) => !find(id)?.snapshot) || first })
      .then((style) => {
        if (!style) return;
        const keys = Object.keys(names).filter((k): k is keyof BrushStyle => Object.hasOwn(style, k));
        const controls = $('#style-fields');
        controls.innerHTML = keys
          .map((k) => {
            const v = style[k],
              id = 'style-' + k;
            let field;
            if (k === 'weight')
              field = `<select id="${id}">${options([
                [400, tr('常规')],
                [500, tr('中等')],
                [600, tr('半粗')],
                [700, tr('粗体')],
              ])}</select>`;
            else if (typeof v === 'number')
              field = `<input type="number" required step="any" id="${id}" min="${k === 'size' ? 3 : 0.01}" max="${k === 'size' ? 96 : 60}" value="${Number(v.toFixed(4))}">`;
            else field = `<input id="${id}" type="color" value="${esc(v)}">`;
            return `<div><label class="sci-toggle"><input type="checkbox" data-enable="${k}">${names[k]}</label>${field}</div>`;
          })
          .join('');
        for (const k of keys) {
          const el = $<HTMLSelectElement | HTMLInputElement>('#style-' + k);
          if (k === 'weight') el.value = String(style[k]);
          el.oninput = () => {
            $<HTMLInputElement>('[data-enable="' + k + '"]').checked = true;
          };
        }
        live(
          p,
          () => {
            const patch: BrushStyle = {};
            for (const k of keys)
              if ($<HTMLInputElement>('[data-enable="' + k + '"]').checked) {
                patch[k] = typeof style[k] === 'number' ? Number(val('style-' + k)) : val('style-' + k);
              }
            // Show the original art until the first change.
            return Object.keys(patch).length
              ? { kind: 'draft', ops: [{ op: 'style.brush', ids, style: patch }] }
              : { kind: 'original' };
          },
          (r, req) => {
            $('#sci-result').innerHTML = image(r);
            return req.kind === 'draft';
          },
          accept(tr('设置外观')),
        );
      })
      .catch(p.error);
  }
  function boolean() {
    const items = chosen();
    if (items.length < 2 || items.some((n) => n.from))
      return warning(
        tr('图形布尔运算'),
        tr('按住 Shift 选择两个或更多闭合的矩形、椭圆或矢量图形。相减会从第一个图形中扣除其余图形。'),
      );
    const p = panel(
      'boolean',
      tr('图形布尔运算'),
      `<div class="sci-segments">${[
        ['union', tr('合并')],
        ['difference', tr('相减')],
        ['intersection', tr('相交')],
        ['xor', tr('异或')],
      ]
        .map(
          ([v, name], i) =>
            `<label><input type="radio" name="operation" value="${v}" ${i ? '' : 'checked'}><span>${name}</span></label>`,
        )
        .join('')}</div>
   <label>${th('基准图形 · 沿用它的颜色')}<select id="bool-base">${options(items.map((n, i) => [n.id, i + 1 + '　' + nodeTitle(n)]))}</select></label>
   <p id="bool-note"></p><div id="sci-result"></div>
   <p>${th('应用后将用一条可编辑的矢量路径替换所选图形。曲线会细分为短线段，可一步撤销。')}</p>`,
      tr('应用运算'),
    );
    const notes: Record<string, string> = {
      union: tr('保留所有图形覆盖的范围。'),
      difference: tr('从基准图形中扣除其余图形覆盖的区域。'),
      intersection: tr('只留下全部图形共同覆盖的区域。'),
      xor: tr('保留被奇数个图形覆盖的区域。'),
    };
    live(
      p,
      () => {
        const first = val('bool-base'),
          kind = $<HTMLInputElement>('input[name=operation]:checked').value;
        $('#bool-note').textContent = notes[kind] ?? '';
        return {
          kind: 'draft',
          ops: [
            {
              op: 'shape.boolean',
              ids: [first, ...items.map((n) => n.id).filter((id) => id !== first)],
              kind,
            },
          ],
        };
      },
      (r) => {
        $('#sci-result').innerHTML = image(r);
      },
      accept(tr('图形布尔运算')),
    );
  }
  function panels() {
    const { root } = SciArrange.index(current());
    const seen = new Set<string>(),
      items: { id: string; name: string }[] = [];
    for (const n of chosen()) {
      if (n.from) continue;
      const id = root(n.id);
      if (!seen.has(id)) items.push({ id, name: id === n.id ? nodeTitle(n) : tr('组 · ') + nodeTitle(n) });
      seen.add(id);
    }
    const pages = state.pages.map((s) => ({ id: s.id, name: pageName(s) }));
    const p = panel(
      'panels',
      tr('多图组合'),
      `<div class="sci-compose">
   <div class="sci-source-list"><label>${th('子图来源')}<select id="panels-from"><option value="pages">${th('工程画板')}</option><option value="items" ${items.length < 2 ? 'disabled' : ''}>${th('选中对象 / 组')}</option></select></label>
   <div id="panels-list"></div><p>${th('按列表顺序编号。选区中的同组对象合并为一幅子图。')}</p></div>
   <div class="sci-panel-options"><label>${th('新画板名称')}<input id="panels-name" required value="${th('组合图')}" maxlength="120"></label>
   <div class="sci-cols">${field('panels-columns', tr('每行子图数'), 2, 1, 64, 1)}
   <label>${th('子图编号')}<select id="panels-labels">${options([
     ['lower', '(a) (b) (c)'],
     ['upper', '(A) (B) (C)'],
     ['number', '(1) (2) (3)'],
     ['none', tr('不编号')],
   ])}</select></label>
   ${field('panels-gap', tr('间距 · mm'), 6, 0)}${field('panels-margin', tr('页边距 · mm'), 5, 0)}${field('panels-size', tr('字号 · pt'), 10, 3, 96)}
   <label class="sci-toggle"><input id="panels-group" type="checkbox" checked>${th('各子图编组')}</label></div></div></div>
   <div id="sci-result"></div>`,
      tr('添加为新画板'),
    );
    const source = $<HTMLSelectElement>('#panels-from'),
      list = $('#panels-list');
    if (items.length >= 2 && pages.length === 1) source.value = 'items';
    function fill() {
      list.innerHTML = (source.value === 'items' ? items : pages)
        .map(
          (
            item,
            i,
          ) => `<div class="sci-panel-row"><label class="sci-toggle"><input type="checkbox" value="${esc(item.id)}" ${i < 64 ? 'checked' : ''}><span class="ellipsis" title="${esc(item.name)}">${esc(item.name)}</span></label>
     <button type="button" data-move="-1" title="${th('前移')}" aria-label="${th('前移')}">${icon('up')}</button><button type="button" data-move="1" title="${th('后移')}" aria-label="${th('后移')}">${icon('down')}</button></div>`,
        )
        .join('');
    }
    source.oninput = fill;
    fill();
    list.onclick = (e) => {
      if (!(e.target instanceof Element)) return;
      const btn = e.target.closest<HTMLButtonElement>('[data-move]');
      if (!btn) return;
      const row = btn.closest('.sci-panel-row');
      if (!row) return;
      const after = btn.dataset.move === '1',
        next = after ? row.nextElementSibling : row.previousElementSibling;
      if (!next) return;
      if (after) next.after(row);
      else next.before(row);
      btn.focus();
      update(true);
    };
    let proposal: Sheet[];
    const update = live(
      p,
      () => {
        const ids = $$<HTMLInputElement>('#panels-list input:checked').map((el) => el.value);
        if (!ids.length) throw Error(tr('至少选择一幅子图。'));
        return {
          kind: 'panels',
          spec: {
            [source.value === 'items' ? 'items' : 'ids']: ids,
            columns: number('panels-columns'),
            name: val('panels-name'),
            labels: val('panels-labels'),
            gapMm: number('panels-gap'),
            marginMm: number('panels-margin'),
            size: number('panels-size'),
            grouped: $<HTMLInputElement>('#panels-group').checked,
          },
        };
      },
      (r) => {
        proposal = r.pages;
        $('#sci-result').innerHTML =
          image(r.preview) + r.warnings.map((w) => `<p class="warn">${esc(message(w))}</p>`).join('');
      },
      () => {
        dlg.close();
        post('page', { ...p.token, id: p.token.pageId, kind: 'import', sheets: proposal });
      },
    );
  }
  function versions() {
    const p = panel(
      'versions',
      tr('历史版本'),
      `<div class="sci-checkpoint"><label for="version-name">${th('记录当前修订 {0}', current().revision)}</label><input id="version-name" maxlength="28" placeholder="${th('例如 投稿前定稿')}"><button type="button" id="version-save" class="secondary">${th('保存版本')}</button></div>
    <div class="sci-version-columns"><div id="version-list" aria-label="${th('版本列表')}"></div><div id="version-detail"></div></div>
    <p>${th('恢复会替换当前工程的全部画板，并在本机保留恢复前的版本。可撤销，保存工程后才会覆盖磁盘原件。')}</p>
    <small>${th('版本仅存本机。手动命名的版本长期保留，自动版本最多保留 30 份、合计 256 MiB。')}</small>`,
      tr('恢复全部画板'),
    );
    const list = $('#version-list'),
      detail = $('#version-detail'),
      save = $<HTMLButtonElement>('#version-save'),
      name = $<HTMLInputElement>('#version-name');
    let selected: string | undefined,
      seq = 0;
    const read = async (key: string, index = 0) => {
      const ticket = ++seq;
      selected = key;
      p.ok.disabled = true;
      tip('');
      for (const el of list.children)
        el.setAttribute('aria-pressed', String(el.getAttribute('data-version') === key));
      detail.innerHTML = `<p>${th('正在验证工程…')}</p>`;
      try {
        const reply = await p.request({ kind: 'versionPreview', key, index });
        if (!reply || ticket !== seq) return;
        detail.innerHTML = `<b class="ellipsis">${esc(reply.title)}</b>${reply.pages.length ? `<select id="version-page" aria-label="${th('预览画板')}">${options(reply.pages.map((a, i) => [i, a]))}</select>` : ''}${image(reply.preview)}`;
        const view = detail.querySelector<HTMLSelectElement>('#version-page');
        if (view) {
          view.value = String(index);
          view.onchange = () => read(key, +view.value);
        }
        p.ok.disabled = false;
      } catch (e) {
        if (p.alive() && ticket === seq) {
          detail.textContent = tr('无法预览此版本。');
          p.error(e);
        }
      }
    };
    const draw = (entries: Version[], key?: string) => {
      const first = entries[0];
      if (!first) {
        list.innerHTML = `<p>${th('没有历史版本')}</p>`;
        detail.innerHTML = `<p>${th('给当前版本命名，或在保存工程时自动留档。版本会保留所有画板和插件快照。')}</p>`;
        return;
      }
      list.innerHTML = entries
        .map(
          (r) =>
            `<button type="button" data-version="${esc(r.id)}"><b class="ellipsis">${esc(r.name || tr('自动保存'))}</b><small>${th('修订 {0} · {1} 张画板', r.revision, r.pages)}</small><small>${esc(new Date(r.date).toLocaleString(locale(), { hour12: false }))}</small></button>`,
        )
        .join('');
      read(key || first.id);
    };
    list.onclick = (e) => {
      if (!(e.target instanceof Element)) return;
      const key = e.target.closest<HTMLButtonElement>('[data-version]')?.dataset.version;
      if (key) read(key);
    };
    save.disabled = true;
    p.request({ kind: 'versions' })
      .then((entries) => {
        if (entries) {
          draw(entries);
          save.disabled = false;
        }
      })
      .catch(p.error);
    save.onclick = async () => {
      if (!name.value.trim()) {
        name.focus();
        tip(tr('请输入版本名称。'), true);
        return;
      }
      save.disabled = p.ok.disabled = true;
      seq++;
      try {
        const r = await p.request({ kind: 'checkpoint', name: name.value.trim() });
        if (r) {
          name.value = '';
          draw(r.entries, r.key);
          list.scrollTop = 0;
          tip(tr('已保存独立版本。'));
        }
      } catch (e) {
        p.error(e);
      } finally {
        save.disabled = false;
      }
    };
    name.onkeydown = (e) => {
      if (e.key === 'Enter' && !e.isComposing) {
        e.stopPropagation();
        e.preventDefault();
        save.click();
      }
    };
    p.ok.onclick = () => {
      if (selected && p.valid() && !p.ok.disabled) {
        dlg.close();
        post('restoreVersion', { ...p.token, key: selected });
      }
    };
  }
  return {
    paint,
    stop: () => {
      generation++;
    },
    commands: {
      versions,
      panels,
      boolean,
      appearance,
      brush: start,
      copyStyle: () => copy(state.selected[0]),
      pasteStyle: () => paste(state.selected),
    },
  };
}
