import { tr } from '../i18n.ts';
import type { Op, Point } from './model';

export interface TexData {
  text: string;
  tex: {
    engine: string;
    width: number;
    height: number;
    baseline: number;
    paths: string[];
    labels: { x: number; y: number; size: number; text: string }[];
  };
}
export interface TexOperations {
  ops: Op[];
  sizeMm: Point;
}

interface MathJax {
  version: string;
  startup: { promise: Promise<unknown> };
  texReset(): void;
  tex2svg(
    source: string,
    options: { display: boolean; em: number; ex: number; containerWidth: number },
  ): HTMLElement;
}

interface MathJaxSettings {
  startup: { typeset: false };
  tex: {
    packages: string[];
    maxMacros: number;
    maxBuffer: number;
    tags: string;
    formatError(jax: unknown, err: unknown): never;
  };
  svg: { fontCache: string; internalSpeechTitles: boolean };
  options: { enableMenu: boolean; enableAssistiveMml: boolean };
}

// Only the packaged script may replace the local settings with its runtime.
declare global {
  interface Window {
    MathJax?: MathJaxSettings | MathJax;
  }
}

interface Glyph {
  kind: string;
  transforms: string[];
  d?: string | null;
  text?: string | null;
  x?: number;
  y?: number;
  size?: number;
  w?: number;
  h?: number;
  stroke?: number;
  x1?: number;
  y1?: number;
  x2?: number;
  y2?: number;
}

// Only numeric geometry and plain glyph text cross the WASM bridge.
export function createTypesetter(
  graphics: (action: 'tex.prepare', text: string, box: number[], glyphs: Glyph[]) => TexData,
  host: Window = window,
) {
  const { document } = host;
  let loading: Promise<MathJax> | undefined;
  function engine() {
    if (loading) return loading;
    loading = new Promise<MathJax>((resolve, reject) => {
      host.MathJax = {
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
        const mj = host.MathJax;
        if (!mj || !('version' in mj) || mj.version !== '3.2.2' || !mj.startup?.promise) {
          reject(new Error(tr('本地公式引擎版本不匹配')));
          return;
        }
        mj.startup.promise.then(() => resolve(mj), reject);
      };
      script.onerror = () => reject(new Error(tr('无法载入本地公式引擎，请检查应用资源')));
      document.head.appendChild(script);
    }).catch((e) => {
      loading = undefined;
      throw e;
    });
    return loading;
  }

  function unwrap(value: string) {
    if (typeof value !== 'string' || !value.trim() || value.length > 2048)
      throw new Error(tr('请输入 1 至 2048 字的 LaTeX 数学公式'));
    let source = value.trim();
    for (const [left, right] of [
      ['$$', '$$'],
      ['$', '$'],
      ['\\[', '\\]'],
      ['\\(', '\\)'],
    ] as const) {
      if (source.startsWith(left) && source.endsWith(right)) {
        source = source.slice(left.length, -right.length).trim();
        break;
      }
    }
    if (!source) throw new Error(tr('请填写公式内容'));
    // Exclude stateful cross-equation references and table constructions
    // that could multiply a tiny input into an unbounded number of columns.
    const unsafe = source.match(
      /\\(?:require|href|url|html\w*|class|id|style|cssId|includegraphics|input|include|write\w*|openout|read|catcode|csname|def|gdef|edef|let|renewcommand|newcommand|newenvironment|DeclareMathOperator|label|ref|eqref|tag|unicode)\b/i,
    );
    if (unsafe) throw new Error(tr('离线公式不支持命令 ') + unsafe[0]);
    // MathJax expands these AMS counts before creating any SVG elements.
    // Bound the number of column pairs before invoking its synchronous API.
    for (const env of source.matchAll(/\\begin\s*\{\s*(?:x{0,2}alignat|alignedat)\*?\s*\}/g)) {
      const rest = source.slice(env.index + env[0].length);
      const count = rest.match(/^\s*(?:\[[tbc]\]\s*)?\{\s*(\d{1,2})\s*\}/);
      if (!count || Number(count[1]) < 1 || Number(count[1]) > 32)
        throw new Error(tr('alignat 需要用花括号指定 1 至 32 对列'));
    }
    if (
      (source.match(/&/g) || []).length > 256 ||
      (source.match(/\\\\/g) || []).length > 120 ||
      (source.match(/\\begin\b/g) || []).length > 24 ||
      (source.match(/\{/g) || []).length > 256 ||
      /\*\s*\{\s*\d+\s*\}\s*\{[clrp|]/.test(source)
    )
      throw new Error(tr('公式结构过于复杂，请拆成多个公式'));
    return source;
  }
  function leaves(svg: SVGSVGElement) {
    const records: Glyph[] = [];
    let count = 0;
    function visit(el: Element, transforms: string[], depth: number) {
      if (++count > 4096 || depth > 64 || records.length >= 512) throw new Error(tr('公式过于复杂，请拆分'));
      const transform = el.getAttribute('transform');
      if (transform) transforms = [...transforms, transform];
      const kind = el.localName;
      const record: Glyph = { kind, transforms };
      const num = (key: string, defaultValue = 0) =>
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
          throw new Error(tr('暂不支持公式中的 {0} 元素', kind));
      }
      records.push(record);
    }
    visit(svg, [], 0);
    return records;
  }
  return async function params(text: string) {
    const source = unwrap(text);
    const mj = await engine();
    try {
      mj.texReset();
      const result = mj.tex2svg(source, { display: true, em: 16, ex: 8, containerWidth: 1280 });
      const svg = result.querySelector('svg');
      if (!svg || svg.querySelector('merror,[data-mjx-error],[data-mml-node="merror"]'))
        throw new Error(tr('公式无法排版'));
      const box = (svg.getAttribute('viewBox') || '')
        .trim()
        .split(/[\s,]+/)
        .map(Number);
      if (box.length !== 4 || !box.every(Number.isFinite))
        throw new Error(tr('无法测量该公式，请检查字体或数学符号'));
      return graphics('tex.prepare', text, box, leaves(svg));
    } catch (error) {
      if (error instanceof Error) throw error;
      const reason =
        typeof error === 'object' && error
          ? ('message' in error && error.message) || ('id' in error && error.id)
          : error;
      throw new Error(tr('请检查公式 · ') + (reason || tr('括号或命令不完整')));
    }
  };
}
