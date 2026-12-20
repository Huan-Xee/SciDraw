import { $, dlg, esc, fmt } from './elements';
import { cancel, current, edit, show, state, tip } from './session';
import type { Op } from './model';

// Each host request resolves to the particular payload returned by
// Desktop::workshop. The document token travels with every request.
interface Token {
  documentId: string;
  revision: number;
  pageId: string;
}
interface PrintMetrics {
  minFont: number | null;
  minStroke: number | null;
}
interface Preview {
  svg: string;
  width: number;
  height: number;
  metrics: PrintMetrics;
}
interface Profile {
  widthMm: number;
  minFont: number;
  minStroke: number;
  minPpi: number;
  format: string;
  ppi: number;
}
interface Proof extends PrintMetrics {
  format: string;
  factor: number;
  formulaCount: number;
  effectivePpi: number;
  pixels: [number, number];
  fonts: { total: number; embedded: number } | null;
  issues: {
    message: string;
    suggestion: string;
    severity: string;
    measured?: number;
    unit?: string;
    objectId?: string;
  }[];
}
export interface Version {
  id: string;
  date: number;
  name: string;
  revision: number;
  pages: number;
}
export interface Sheet {
  name: string;
  content: { nodes: unknown[] };
}
interface ImportResult {
  pages: Sheet[];
  preview: Preview;
  warnings: string[];
}
export type BrushStyle = Partial<
  Record<'weight' | 'size' | 'strokePt' | 'fill' | 'ink' | 'accent', number | string>
>;

type PreviewRequest =
  | { kind: 'draft'; ops: Op[] }
  | { kind: 'original' }
  | { kind: 'check'; profile: Profile }
  | { kind: 'panels'; spec: Record<string, unknown> };

type Request =
  | PreviewRequest
  | { kind: 'versions' }
  | { kind: 'versionPreview'; key: string; index: number }
  | { kind: 'checkpoint'; name: string }
  | { kind: 'styleSample'; id: string }
  | { kind: 'import'; format: string; source?: string }
  | { kind: 'diagram'; source?: string; mode: string }
  | { kind: 'mediaOpen'; photo: boolean }
  | { kind: 'paper' }
  | { kind: 'outline'; text: string; mode: string };

interface Replies {
  draft: Preview;
  original: Preview;
  check: Proof;
  panels: ImportResult;
  versions: Version[];
  versionPreview: { title: string; pages: string[]; preview: Preview };
  checkpoint: { entries: Version[]; key: string };
  styleSample: BrushStyle;
  import: ImportResult | null;
  diagram: ImportResult;
  mediaOpen: { ticket: string } | null;
  paper: { text: string; pages: number; truncated: boolean } | null;
  outline: string;
}

export function workshop<R extends Request>(token: Token, request: R): Promise<Replies[R['kind']]> {
  return window.sciWorkshop({ ...request, ...token }) as Promise<Replies[R['kind']]>;
}

export const val = (id: string) =>
  $<HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement>('#' + id).value;
export const number = (id: string) => $<HTMLInputElement>('#' + id).valueAsNumber;
export const field = (
  id: string,
  name: string,
  n: number,
  min = 10,
  max = 1000,
  step: number | 'any' = 'any',
) =>
  `<label>${name}<input required type="number" step="${step}" min="${min}" max="${max}" value="${n}" id="${id}"></label>`;
export const image = (p: Preview) =>
  `<figure class="sci-preview"><img alt="当前方案矢量预览" src="data:image/svg+xml;charset=utf-8,${esc(encodeURIComponent(p.svg))}"><figcaption>${fmt(p.width)} × ${fmt(p.height)} mm</figcaption></figure>`;
export function panel(name: string, title: string, html: string, apply: string, extra = '') {
  const token = {
    revision: current().revision,
    documentId: current().documentId,
    pageId: state.activePage,
  };
  show(
    name,
    title,
    `<section class="sci-panel" id="sci-${name}">${html}</section>`,
    cancel() + extra + `<button type="button" id="sci-apply" class="primary" disabled>${apply}</button>`,
  );
  const root = $('.sci-panel'),
    ok = $<HTMLButtonElement>('#sci-apply');
  const alive = () => dlg.open && root.isConnected;
  const valid = () => {
    if (!alive()) return false;
    if (
      token.revision === current().revision &&
      token.pageId === state.activePage &&
      token.documentId === current().documentId
    )
      return true;
    tip('图稿已变化，请关闭面板后重新操作。', true);
    ok.disabled = true;
    return false;
  };
  const request = async <R extends Request>(r: R) => {
    if (!valid()) return null;
    const answer = await workshop(token, r);
    return valid() ? answer : null;
  };
  const error = (e: unknown) => {
    if (alive()) tip(e instanceof Error ? e.message : String(e), true);
  };
  return { token, root, ok, alive, valid, request, error };
}
// Discard any late replies after a field change or a different dialog.
export function live<R extends PreviewRequest>(
  p: ReturnType<typeof panel>,
  read: () => R,
  render: (result: Replies[R['kind']], req: R) => void | boolean,
  commit: (req: R) => void,
) {
  let seq = 0,
    pending: R | null,
    timer: number | undefined;
  const update = (now = false) => {
    const ticket = ++seq;
    p.ok.disabled = true;
    pending = null;
    clearTimeout(timer);
    $('#sci-result').innerHTML = '<p>正在生成预览…</p>';
    tip('');
    timer = window.setTimeout(
      async () => {
        if (!p.valid()) return;
        try {
          if (p.root.querySelector(':invalid')) throw Error('请填写范围内的数值。');
          const req = read(),
            result = await p.request(req);
          if (!result || ticket !== seq) return;
          pending = req;
          p.ok.disabled = render(result, req) === false;
        } catch (e) {
          if (p.alive() && ticket === seq) {
            $('#sci-result').replaceChildren();
            p.error(e);
          }
        }
      },
      now ? 0 : 180,
    );
  };
  p.root.oninput = () => update();
  p.ok.onclick = () => {
    if (p.valid() && pending && !p.ok.disabled) commit(pending);
  };
  update(true);
  return update;
}
export const accept = (label: string) => (r: Extract<PreviewRequest, { kind: 'draft' | 'original' }>) => {
  if (r.kind !== 'draft') return;
  dlg.close();
  edit(r.ops, label);
};
