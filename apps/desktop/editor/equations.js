'use strict';

// Load the offline typesetter on first use. Only numeric geometry and plain
// glyph text cross the WASM bridge, never a user-supplied SVG or an HTML tree.
window.SciEquations = (() => {
  const examples = [
    ['分式', String.raw`\frac{a+b}{c+d}`],
    ['根式', String.raw`\sqrt{x^2+y^2}`],
    ['求和', String.raw`\sum_{i=1}^{n} x_i^2`],
    ['积分', String.raw`\int_0^\infty e^{-x^2}\,\mathrm{d}x`],
    ['矩阵', String.raw`\begin{bmatrix}a & b \\ c & d\end{bmatrix}`],
    ['分段', String.raw`f(x)=\begin{cases}x^2 & x\geq 0 \\ -x & x<0\end{cases}`],
    ['多行', String.raw`\begin{aligned}y &= ax+b \\ z &= cy+d\end{aligned}`],
    ['希腊字母', String.raw`\alpha+\beta=\gamma`],
  ];
  const initial = String.raw`\bar{x}=\frac{1}{n}\sum_{i=1}^{n}x_i`;
  let loading;
  function engine() {
    if (loading) return loading;
    loading = new Promise((resolve, reject) => {
      window.MathJax = {
        startup: { typeset: false },
        // No extension autoload, links, HTML, user-defined macros, or remote
        // files. Unknown commands must fail instead of producing red labels.
        tex: {
          packages: ['base', 'ams'],
          maxMacros: 1000,
          maxBuffer: 8192,
          tags: 'none',
          formatError(_jax, err) {
            throw err;
          },
        },
        svg: { fontCache: 'none', internalSpeechTitles: false },
        options: { enableMenu: false, enableAssistiveMml: false },
      };
      const script = document.createElement('script');
      script.src = '/editor/tex-svg.js';
      script.onload = () => {
        const mj = window.MathJax;
        if (mj.version !== '3.2.2' || !mj.startup?.promise) {
          reject(new Error('本地公式引擎版本不匹配'));
          return;
        }
        mj.startup.promise.then(() => resolve(mj), reject);
      };
      script.onerror = () => reject(new Error('无法载入本地公式引擎，请检查应用资源'));
      document.head.appendChild(script);
    }).catch((e) => {
      loading = undefined;
      throw e;
    });
    return loading;
  }

  function unwrap(value) {
    if (typeof value !== 'string' || !value.trim() || value.length > 2048)
      throw new Error('请输入 1 至 2048 字的 LaTeX 数学公式');
    let source = value.trim();
    for (const [left, right] of [
      ['$$', '$$'],
      ['$', '$'],
      ['\\[', '\\]'],
      ['\\(', '\\)'],
    ]) {
      if (source.startsWith(left) && source.endsWith(right)) {
        source = source.slice(left.length, -right.length).trim();
        break;
      }
    }
    if (!source) throw new Error('请填写公式内容');
    // Exclude stateful cross-equation references and table constructions
    // that could multiply a tiny input into an unbounded number of columns.
    const unsafe = source.match(
      /\\(?:require|href|url|html\w*|class|id|style|cssId|includegraphics|input|include|write\w*|openout|read|catcode|csname|def|gdef|edef|let|renewcommand|newcommand|newenvironment|DeclareMathOperator|label|ref|eqref|tag|unicode)\b/i,
    );
    if (unsafe) throw new Error('离线公式不支持命令 ' + unsafe[0]);
    // MathJax expands these AMS counts before creating any SVG elements.
    // Bound the number of column pairs before invoking its synchronous API.
    for (const env of source.matchAll(/\\begin\s*\{\s*(?:x{0,2}alignat|alignedat)\*?\s*\}/g)) {
      const rest = source.slice(env.index + env[0].length);
      const count = rest.match(/^\s*(?:\[[tbc]\]\s*)?\{\s*(\d{1,2})\s*\}/);
      if (!count || Number(count[1]) < 1 || Number(count[1]) > 32)
        throw new Error('alignat 需要用花括号指定 1 至 32 对列');
    }
    if (
      (source.match(/&/g) || []).length > 256 ||
      (source.match(/\\\\/g) || []).length > 120 ||
      (source.match(/\\begin\b/g) || []).length > 24 ||
      (source.match(/\{/g) || []).length > 256 ||
      /\*\s*\{\s*\d+\s*\}\s*\{[clrp|]/.test(source)
    )
      throw new Error('公式结构过于复杂，请拆成多个公式');
    return source;
  }
  function leaves(svg) {
    const records = [];
    let count = 0;
    function visit(el, transforms, depth) {
      if (++count > 4096 || depth > 64 || records.length >= 512) throw new Error('公式过于复杂，请拆分');
      const transform = el.getAttribute('transform');
      if (transform) transforms = [...transforms, transform];
      const kind = el.localName;
      const record = { kind, transforms };
      const num = (key, defaultValue = 0) =>
        el.hasAttribute(key) ? Number(el.getAttribute(key)) : defaultValue;
      switch (kind) {
        case 'svg':
        case 'g':
          for (const child of el.children) visit(child, transforms, depth + 1);
          return;
        case 'path':
          record.d = el.getAttribute('d');
          // MathJax emits an empty path for invisible function application
          // and a few spacing operators. The parent retains the advance.
          if (!record.d) return;
          break;
        case 'text':
          Object.assign(record, {
            text: el.textContent,
            x: num('x'),
            y: num('y'),
            size: parseFloat(el.getAttribute('font-size') || '1000'),
          });
          break;
        case 'rect':
          Object.assign(record, {
            x: num('x'),
            y: num('y'),
            w: num('width'),
            h: num('height'),
            stroke: el.getAttribute('fill') === 'none' ? num('stroke-width', 67) : 0,
          });
          break;
        case 'line':
          Object.assign(record, {
            x1: num('x1'),
            y1: num('y1'),
            x2: num('x2'),
            y2: num('y2'),
            stroke: num('stroke-width', 60),
          });
          break;
        case 'title':
          return;
        default:
          throw new Error('暂不支持公式中的 ' + kind + ' 元素');
      }
      records.push(record);
    }
    visit(svg, [], 0);
    return records;
  }
  async function params(text) {
    const source = unwrap(text);
    const mj = await engine();
    try {
      mj.texReset();
      const result = mj.tex2svg(source, { display: true, em: 16, ex: 8, containerWidth: 1280 });
      const svg = result.querySelector('svg');
      if (!svg || svg.querySelector('merror,[data-mjx-error],[data-mml-node="merror"]'))
        throw new Error('公式无法排版');
      const box = svg
        .getAttribute('viewBox')
        .trim()
        .split(/[\s,]+/)
        .map(Number);
      if (!box.every(Number.isFinite)) throw new Error('无法测量该公式，请检查字体或数学符号');
      return graphics('tex.prepare', text, box, leaves(svg));
    } catch (error) {
      if (error instanceof Error) throw error;
      throw new Error('请检查公式 · ' + (error.message || error.id || '括号或命令不完整'));
    }
  }

  function preview(container, tex) {
    const ns = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(ns, 'svg');
    svg.setAttribute('viewBox', [0, 0, tex.width, tex.height].join(' '));
    svg.setAttribute('aria-label', '公式预览');
    svg.style.width = (tex.width / 1000) * 45 + 'px';
    for (const d of tex.paths) {
      const path = document.createElementNS(ns, 'path');
      path.setAttribute('d', d);
      svg.appendChild(path);
    }
    for (const label of tex.labels) {
      const text = document.createElementNS(ns, 'text');
      for (const k of ['x', 'y']) text.setAttribute(k, label[k]);
      text.setAttribute('font-size', label.size);
      text.textContent = label.text;
      svg.appendChild(text);
    }
    container.replaceChildren(svg);
  }

  function open(node = null) {
    if (node?.locks?.params) return tip('请先解锁公式参数', true);
    const page = state.activePage;
    const doc = current();
    const revision = doc.revision;
    const board = paper();
    const fixed = node?.locks?.style;
    show(
      'equation',
      node ? '编辑 LaTeX 公式' : '插入 LaTeX 公式',
      `
      <div class="equation-editor">
        <div class="spread"><label for="tex-source">LaTeX 数学源式</label>
          <label class="tex-size">字号 · pt<input type="number" min="3" max="96" step="0.5"
            id="tex-size" aria-label="公式字号" value="${node?.overrides?.size ?? 8}" ${fixed ? 'disabled' : ''}></label>
        </div>
        <textarea id="tex-source" rows="4" maxlength="2048" spellcheck="false"
          autocorrect="off" autocapitalize="off" aria-describedby="tex-note"></textarea>
        <div class="tex-templates" role="group" aria-label="插入公式片段">
          ${examples.map(([label], i) => `<button type="button" data-formula="${i}">${label}</button>`).join('')}
        </div>
        <div class="spread"><b>矢量预览</b><small id="tex-metrics" aria-live="polite"></small></div>
        <div id="tex-preview"></div>
        <small id="tex-note">本地 MathJax · 支持 TeX 数学与 AMS 环境。选中文字后点片段即可替换。</small>
      </div>`,
      cancel() +
        `<button type="button" class="primary" disabled id="tex-add">${node ? '应用修改' : '插入公式'}</button>`,
    );
    const input = $('#tex-source'),
      size = $('#tex-size'),
      view = $('#tex-preview'),
      apply = $('#tex-add');
    const problem = $('#dialog #problem'),
      metrics = $('#tex-metrics');
    input.value = node?.params.text ?? initial;
    let timer,
      sequence = 0,
      pending;
    const alive = () =>
      input.isConnected &&
      dlg.open &&
      page === state.activePage &&
      revision === current().revision &&
      doc.documentId === current().documentId;
    function update(immediate = false) {
      clearTimeout(timer);
      const id = ++sequence;
      pending = null;
      apply.disabled = true;
      metrics.textContent = '排版中…';
      problem.textContent = '';
      timer = setTimeout(
        async () => {
          if (!alive()) return;
          try {
            const data = await params(input.value);
            if (id !== sequence || !alive()) return;
            const result = graphics('tex.operations', data, node, { size: size.valueAsNumber, board });
            if (!node) {
              result.ops[0].atMm = graphics('gesture.insert', current(), {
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
            metrics.textContent = '请检查源式或尺寸';
            view.replaceChildren();
            problem.textContent = error.message || String(error);
          }
        },
        immediate ? 0 : 160,
      );
    }
    for (const el of [input, size]) {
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
    for (const button of dlg.querySelectorAll('[data-formula]')) {
      button.onclick = () => {
        input.setRangeText(
          examples[Number(button.dataset.formula)][1],
          input.selectionStart,
          input.selectionEnd,
          'select',
        );
        input.focus();
        update(true);
      };
    }
    apply.onclick = () => {
      if (!alive()) return tip('画板或图稿已变化，请重新打开公式', true);
      if (!pending?.length) return;
      edit(pending, node ? '编辑 LaTeX 公式' : '插入 LaTeX 公式');
      dlg.close();
    };
    dlg.addEventListener('close', () => clearTimeout(timer), { once: true });
    input.focus();
    input.select();
    update(true);
  }
  return { open, params };
})();
