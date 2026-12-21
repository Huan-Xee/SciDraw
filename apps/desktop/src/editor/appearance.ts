import { tr, th } from '../i18n.ts';
import { $, esc, icon } from './elements';
import { graphics } from './graphics';
import { accept, image, live, number, panel, val, type BrushStyle } from './panel';
import { chosen, nodeTitle, state, tip } from './session';
import type { Op } from './model';

type Tab = 'paint' | 'effects' | 'transform';
const checkbox = (id: string, label: string, checked = false) =>
  `<label class="sci-toggle"><input id="fx-${id}" type="checkbox" ${checked ? 'checked' : ''}>${esc(label)}</label>`;
const on = (key: string) => $<HTMLInputElement>('#fx-' + key)?.checked;
function numeric(id: string, n: number, min: number, max: number, step = 'any') {
  return `<input id="${id}" type="number" step="${step}" min="${min}" max="${max}" required value="${Number(n.toFixed(4))}">`;
}
function slider(key: string, label: string, n: number, min: number, max: number, step = 1) {
  return `<div class="fx-slider"><label for="fx-${key}">${esc(label)}</label>${numeric('fx-' + key, n, min, max)}
    <input type="range" min="${min}" max="${max}" step="${step}" value="${n}" data-range="${key}" aria-label="${esc(label)}"></div>`;
}
function color(id: string, label: string, value: string) {
  const v = esc(value);
  return `<div class="fx-color"><input aria-label="${esc(label)}" type="color" id="${id}" value="${v}"><input type="text" autocorrect="off" spellcheck="false" aria-label="${esc(label)} HEX" data-hex="${id}" required maxlength="7" pattern="#[a-fA-F0-9]{6}" value="${v}"></div>`;
}

// Keep the temporary values in the sheet. Every accepted preview consists of
// ordinary Rust document operations and is committed as one undo step.
export async function appearance(initial: Tab = 'paint') {
  const ids = [...state.selected];
  const source = chosen().find((n) => !n.snapshot) || chosen()[0];
  if (!source) return tip(tr('先选择图形、文字或连线。'), true);
  const capabilities = graphics('appearance', source);
  const shape = source.from ? undefined : source;
  const canStyle = !source.snapshot && (ids.length > 1 || (!source.locked && !source.locks?.style));
  const canTransform = !!shape && ids.length === 1 && !shape.locks.position;
  if (!canStyle && !canTransform) return tip(tr('请先解锁所选图形'), true);
  const p = panel(
    'appearance',
    tr('设置外观'),
    `<div class="fx-form"><div id="fx-tabs"></div><div id="fx-sections"></div></div>
    <div class="fx-preview"><strong class="ellipsis">${ids.length === 1 ? esc(nodeTitle(source)) : th('已选择 {0} 个对象', ids.length)}</strong>
      <div id="sci-result"></div>
      ${ids.length === 1 ? '' : `<p>${th('取第一个可用对象的样式，修改或勾选要同步的项目。锁定对象及不适用的属性会跳过。')}</p>`}
    </div>`,
    tr('应用样式'),
  );
  try {
    const style = canStyle ? await p.request({ kind: 'styleSample', id: source.id }) : {};
    if (!style) return;
    const labels: Record<keyof BrushStyle, string> = {
      fill: tr('填充'),
      accent: tr('强调 / 描边'),
      ink: tr('文字'),
      strokePt: tr('线宽 · pt'),
      size: tr('字号 · pt'),
      weight: tr('字重'),
    };
    const keys = Object.keys(labels).filter((k): k is keyof BrushStyle => Object.hasOwn(style, k));
    const paint = keys
      .map((key) => {
        const id = 'style-' + key,
          v = style[key],
          label = labels[key];
        let input: string;
        if (key === 'weight')
          input = `<select id="${id}">${[tr('常规'), tr('中等'), tr('半粗'), tr('粗体')]
            .map((name, i) => {
              const weight = 400 + i * 100;
              return `<option value="${weight}" ${weight === v ? 'selected' : ''}>${esc(name)}</option>`;
            })
            .join('')}</select>`;
        else if (typeof v === 'number')
          input = numeric(id, v, key === 'size' ? 3 : 0.01, key === 'size' ? 96 : 60);
        else input = color(id, label, String(v));
        return `<div class="fx-row" data-paint="${key}"><label class="sci-toggle"><input type="checkbox" data-enable="${key}">${esc(label)}</label>${input}</div>`;
      })
      .join('');
    const effects: string[] = [];
    if (canStyle && capabilities.opacity) {
      effects.push(slider('opacity', tr('不透明度 · %'), (style.opacity ?? 1) * 100, 0, 100));
      if (capabilities.radius !== null)
        effects.push(
          slider(
            'radiusMm',
            tr('圆角 · mm'),
            capabilities.radius,
            0,
            Math.max(capabilities.maxRadius, capabilities.radius),
            0.1,
          ),
        );
      if (capabilities.gradient && keys.includes('fill')) {
        const g = style.gradient;
        effects.push(`<div class="fx-switch">${checkbox('gradient', tr('渐变填充'), !!g)}
          <div data-optional="gradient">
            <div class="fx-row"><label for="fx-start">${th('起始色')}</label>${color('fx-start', tr('起始色'), String(style.fill))}</div>
            <div class="fx-row"><label for="fx-end">${th('结束色')}</label>${color('fx-end', tr('结束色'), g?.end ?? '#4276DE')}</div>
            ${slider('angle', tr('渐变角度 · °'), g?.angle ?? 45, -360, 360)}
          </div></div>`);
      }
      if (capabilities.shadow) {
        const s = style.shadow;
        effects.push(`<div class="fx-switch">${checkbox('shadow', tr('阴影'), !!s)}
         <div data-optional="shadow">
          <div class="fx-row"><label for="fx-shade">${th('阴影颜色')}</label>${color('fx-shade', tr('阴影颜色'), s?.color ?? '#273D63')}</div>
          ${slider('alpha', tr('阴影不透明度 · %'), (s?.opacity ?? 0.24) * 100, 0, 100)}
          <div class="fx-pair"><label>${th('水平偏移 · mm')}${numeric('fx-x', s?.x ?? 1.2, -50, 50)}</label>
          <label>${th('垂直偏移 · mm')}${numeric('fx-y', s?.y ?? 1.4, -50, 50)}</label></div>
        </div></div>`);
      }
    }
    const transform = canTransform
      ? `
      ${slider('rotationDeg', tr('旋转 · °'), shape.rotationDeg, -360, 360, 0.5)}
      <div class="fx-angles">${[-90, -45, 0, 45, 90, 180].map((a) => `<button type="button" data-angle="${a}">${a}°</button>`).join('')}</div>
      ${slider('skewDeg', tr('倾斜 · °'), shape.skewDeg ?? 0, -65, 65, 0.5)}
      <div class="fx-pair">${checkbox('flipX', tr('水平翻转'), shape.flipX)}${checkbox('flipY', tr('垂直翻转'), shape.flipY)}</div>
      <p>${th('拖动蓝色手柄旋转，按住 Shift 每次旋转 15°。拖动橙色菱形可倾斜。')}</p>
      <button type="button" id="fx-reset" class="secondary">${icon('undo')}${th('重置变换')}</button>
    `
      : '';
    const sections: [Tab, string, string][] = [];
    if (paint) sections.push(['paint', tr('样式'), paint]);
    if (effects.length) sections.push(['effects', tr('效果'), effects.join('')]);
    if (transform) sections.push(['transform', tr('变换'), transform]);
    const tabs = $('#fx-tabs');
    tabs.innerHTML = sections
      .map(([key, name]) => `<button type="button" data-tab="${key}">${esc(name)}</button>`)
      .join('');
    $('#fx-sections').innerHTML = sections
      .map(
        ([k, , html]) => `<div data-sheet="${k}" ${k === 'paint' ? 'id="style-fields"' : ''}>${html}</div>`,
      )
      .join('');
    function tab(name: string) {
      for (const entry of p.root.querySelectorAll<HTMLElement>('[data-tab]'))
        entry.setAttribute('aria-pressed', String(entry.dataset.tab === name));
      for (const section of p.root.querySelectorAll<HTMLElement>('[data-sheet]'))
        section.hidden = section.dataset.sheet !== name;
    }
    tab(sections.some((s) => s[0] === initial) ? initial : sections[0]![0]);
    const input = (name: string) => $<HTMLInputElement>('#' + name);
    const enable = (k: string) => $<HTMLInputElement>('[data-enable="' + k + '"]');
    const dirty = new Set<string>();
    function optional() {
      for (const area of p.root.querySelectorAll<HTMLElement>('[data-optional]')) {
        area.hidden = !on(area.dataset.optional!);
        for (const el of area.querySelectorAll('input')) el.disabled = area.hidden;
      }
    }
    optional();
    p.root.addEventListener('click', (e) => {
      if (!(e.target instanceof Element)) return;
      const b = e.target.closest('button');
      if (b?.dataset.tab) tab(b.dataset.tab);
      if (b?.dataset.angle || b?.id === 'fx-reset') {
        if (b.id === 'fx-reset') {
          input('fx-skewDeg').value = '0';
          input('fx-flipX').checked = input('fx-flipY').checked = false;
          for (const k of ['skewDeg', 'flipX', 'flipY']) dirty.add(k);
          const range = $<HTMLInputElement>('[data-range="skewDeg"]');
          if (range) range.value = '0';
        }
        const rotation = input('fx-rotationDeg');
        rotation.value = b.dataset.angle ?? '0';
        rotation.dispatchEvent(new Event('input', { bubbles: true }));
      }
    });
    p.root.addEventListener('input', (e) => {
      const t = e.target;
      if (!(t instanceof HTMLInputElement || t instanceof HTMLSelectElement)) return;
      const hex = t.dataset.hex;
      if (hex && t.validity.valid) input(hex).value = t.value;
      if (t instanceof HTMLInputElement && t.type === 'color')
        $<HTMLInputElement>('[data-hex="' + t.id + '"]').value = t.value.toUpperCase();
      const id = hex || t.id;
      const key = t.dataset.range || id.replace(/^fx-/, '');
      if (t.dataset.range) input('fx-' + key).value = t.value;
      else if (id.startsWith('fx-')) {
        const range = $<HTMLInputElement>('[data-range="' + key + '"]');
        if (range) range.value = t.value;
      }
      if (id.startsWith('style-')) enable(id.slice(6)).checked = true;
      if (id === 'fx-start' || id === 'style-fill') {
        const dest = id === 'fx-start' ? 'style-fill' : 'fx-start';
        if (input(dest) && t.validity.valid) {
          input(dest).value = t.value;
          $<HTMLInputElement>('[data-hex="' + dest + '"]').value = t.value.toUpperCase();
        }
        enable('fill').checked = true;
      }
      if (id.startsWith('fx-') || t.dataset.range)
        dirty.add(t.closest<HTMLElement>('[data-optional]')?.dataset.optional || key);
      optional();
    });
    live(
      p,
      () => {
        const patch: Record<string, unknown> = {};
        const motion: Record<string, unknown> = {};
        const ops: Op[] = [];
        for (const k of keys)
          if (enable(k).checked)
            patch[k] = typeof style[k] === 'number' ? Number(val('style-' + k)) : val('style-' + k);
        if (dirty.has('opacity')) patch.opacity = number('fx-opacity') / 100;
        if (dirty.has('radiusMm')) patch.radiusMm = number('fx-radiusMm');
        if (dirty.has('gradient'))
          patch.gradient = on('gradient') ? { end: val('fx-end'), angle: number('fx-angle') } : null;
        if (dirty.has('shadow'))
          patch.shadow = on('shadow')
            ? {
                color: val('fx-shade'),
                x: number('fx-x'),
                y: number('fx-y'),
                opacity: number('fx-alpha') / 100,
              }
            : null;
        for (const k of ['rotationDeg', 'skewDeg', 'flipX', 'flipY'])
          if (dirty.has(k)) motion[k] = k.startsWith('flip') ? on(k) : number('fx-' + k);
        if (Object.keys(patch).length) ops.push({ op: 'style.brush', ids, style: patch });
        if (Object.keys(motion).length) ops.push({ op: 'node.transform', id: source.id, patch: motion });
        return ops.length ? { kind: 'draft', ops } : { kind: 'original' };
      },
      (r, req) => {
        $('#sci-result').innerHTML = image(r);
        return req.kind === 'draft';
      },
      accept(tr('设置外观')),
    );
  } catch (e) {
    p.error(e);
  }
}
