import { message, tr, th } from '../i18n.ts';
import type { Item, Op } from './model';
import type { TexData } from './tex';
import type { graphics } from './graphics';
import type * as session from './session';

interface EquationHost {
  dlg: HTMLDialogElement;
  onDismiss?: typeof session.onDismiss;
  graphics: typeof graphics;
  params(text: string): Promise<TexData>;
  activePage(): string;
  current: typeof session.current;
  paper: typeof session.paper;
  show: typeof session.show;
  cancel: typeof session.cancel;
  edit: typeof session.edit;
  tip: typeof session.tip;
}

export function openEquation(
  { dlg, onDismiss, graphics, params, activePage, current, paper, show, cancel, edit, tip }: EquationHost,
  node: Item | null = null,
) {
  const document = dlg.ownerDocument;
  const $ = <T extends HTMLElement = HTMLElement>(selector: string) => {
    const element = dlg.querySelector<T>(selector);
    if (!element) throw new Error(tr('找不到公式控件 ') + selector);
    return element;
  };
  const examples: [string, string][] = [
    [tr('分式'), String.raw`\frac{a+b}{c+d}`],
    [tr('根式'), String.raw`\sqrt{x^2+y^2}`],
    [tr('求和'), String.raw`\sum_{i=1}^{n} x_i^2`],
    [tr('积分'), String.raw`\int_0^\infty e^{-x^2}\,\mathrm{d}x`],
    [tr('矩阵'), String.raw`\begin{bmatrix}a & b \\ c & d\end{bmatrix}`],
    [tr('分段'), String.raw`f(x)=\begin{cases}x^2 & x\geq 0 \\ -x & x<0\end{cases}`],
    [tr('多行'), String.raw`\begin{aligned}y &= ax+b \\ z &= cy+d\end{aligned}`],
    [tr('希腊字母'), String.raw`\alpha+\beta=\gamma`],
  ];
  const initial = String.raw`\bar{x}=\frac{1}{n}\sum_{i=1}^{n}x_i`;
  function preview(container: HTMLElement, tex: TexData['tex']) {
    const ns = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(ns, 'svg');
    svg.setAttribute('viewBox', [0, 0, tex.width, tex.height].join(' '));
    svg.setAttribute('aria-label', tr('公式预览'));
    svg.style.width = (tex.width / 1000) * 45 + 'px';
    for (const d of tex.paths) {
      const path = document.createElementNS(ns, 'path');
      path.setAttribute('d', d);
      svg.appendChild(path);
    }
    for (const label of tex.labels) {
      const text = document.createElementNS(ns, 'text');
      for (const k of ['x', 'y'] as const) text.setAttribute(k, String(label[k]));
      text.setAttribute('font-size', String(label.size));
      text.textContent = label.text;
      svg.appendChild(text);
    }
    container.replaceChildren(svg);
  }

  if (node?.from) return tip(tr('请选择公式图形'), true);
  if (node?.locks?.params) return tip(tr('请先解锁公式参数'), true);
  const page = activePage();
  const doc = current();
  const revision = doc.revision;
  const board = paper();
  const fixed = node?.locks?.style;
  show(
    'equation',
    node ? tr('编辑 LaTeX 公式') : tr('插入 LaTeX 公式'),
    `
      <div class="equation-editor">
        <div class="spread"><label for="tex-source">${th('LaTeX 数学源式')}</label>
          <label class="tex-size">${th('字号 · pt')}<input type="number" min="3" max="96" step="0.5"
            id="tex-size" aria-label="${th('公式字号')}" value="${node?.overrides?.size ?? 8}" ${fixed ? 'disabled' : ''}></label>
        </div>
        <textarea id="tex-source" rows="4" maxlength="2048" spellcheck="false"
          autocorrect="off" autocapitalize="off" aria-describedby="tex-note"></textarea>
        <div class="tex-templates" role="group" aria-label="${th('插入公式片段')}">
          ${examples.map(([label], i) => `<button type="button" data-formula="${i}">${label}</button>`).join('')}
        </div>
        <div class="spread"><b>${th('矢量预览')}</b><small id="tex-metrics" aria-live="polite"></small></div>
        <div id="tex-preview"></div>
        <small id="tex-note">${th('本地 MathJax · 支持 TeX 数学与 AMS 环境。选中文字后点片段即可替换。')}</small>
      </div>`,
    cancel() +
      `<button type="button" class="primary" disabled id="tex-add">${node ? tr('应用修改') : tr('插入公式')}</button>`,
  );
  const input = $<HTMLTextAreaElement>('#tex-source'),
    size = $<HTMLInputElement>('#tex-size'),
    view = $('#tex-preview'),
    apply = $<HTMLButtonElement>('#tex-add');
  const problem = $('#problem'),
    metrics = $('#tex-metrics');
  input.value = node?.params.text ?? initial;
  let timer: ReturnType<typeof setTimeout> | undefined,
    sequence = 0,
    pending: Op[] | null;
  const alive = () =>
    input.isConnected &&
    dlg.open &&
    page === activePage() &&
    revision === current().revision &&
    doc.documentId === current().documentId;
  function update(immediate = false) {
    clearTimeout(timer);
    const id = ++sequence;
    pending = null;
    apply.disabled = true;
    metrics.textContent = tr('排版中…');
    problem.textContent = '';
    timer = setTimeout(
      async () => {
        if (!alive()) return;
        try {
          const data = await params(input.value);
          if (id !== sequence || !alive()) return;
          const result = graphics('tex.operations', data, node, { size: size.valueAsNumber, board });
          if (!node) {
            const create = result.ops[0];
            if (!create) throw new Error(tr('无法插入公式'));
            create.atMm = graphics('gesture.insert', current(), {
              kind: 'component',
              sizeMm: result.sizeMm,
            });
          }
          preview(view, data.tex);
          metrics.textContent = result.sizeMm.join(' × ') + ' mm';
          pending = result.ops;
          apply.disabled = !pending.length;
        } catch (error) {
          if (id !== sequence || !alive()) return;
          metrics.textContent = tr('请检查源式或尺寸');
          view.replaceChildren();
          problem.textContent = message(error instanceof Error ? error.message : String(error));
        }
      },
      immediate ? 0 : 160,
    );
  }
  const fields: HTMLElement[] = [input, size];
  for (const el of fields) {
    el.addEventListener('input', () => update());
    el.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') return;
      event.stopPropagation();
      if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
        event.preventDefault();
        apply.click();
      }
    });
  }
  for (const button of dlg.querySelectorAll<HTMLButtonElement>('[data-formula]')) {
    button.onclick = () => {
      const example = examples[Number(button.dataset.formula)];
      if (!example) return;
      input.setRangeText(example[1], input.selectionStart, input.selectionEnd, 'select');
      input.focus();
      update(true);
    };
  }
  apply.onclick = () => {
    if (!alive()) return tip(tr('画板或图稿已变化，请重新打开公式'), true);
    if (!pending?.length) return;
    edit(pending, node ? tr('编辑 LaTeX 公式') : tr('插入 LaTeX 公式'));
    dlg.close();
  };
  if (onDismiss) onDismiss(() => clearTimeout(timer));
  else dlg.addEventListener('close', () => clearTimeout(timer), { once: true });
  input.focus();
  input.select();
  update(true);
}
