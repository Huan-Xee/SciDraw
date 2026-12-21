import { tr, th } from '../i18n.ts';
import type { Diagram, EditorSnapshot } from './model';
import type * as elements from './elements';
import type * as session from './session';

interface PackStudioHost {
  button: typeof elements.button;
  esc: typeof elements.esc;
  icon: typeof elements.icon;
  dlg: HTMLDialogElement;
  current(): Diagram;
  getState(): EditorSnapshot;
  tip: typeof session.tip;
  show: typeof session.show;
  candidate: typeof session.candidate;
  cancel: typeof session.cancel;
  post: typeof session.post;
}

// The native command rebuilds the selection from the active document. The UI
// submits metadata and a selection token only, never editable scene data.
export function createPackStudio({
  button,
  tip,
  current,
  getState,
  show,
  esc,
  candidate,
  cancel,
  icon,
  dlg,
  post,
}: PackStudioHost) {
  const launchButton = () => button('packStudio', tr('从选区制作插件'), 'plugin');
  const field = (key: string) => {
    const el = dlg.querySelector<HTMLInputElement | HTMLSelectElement>('#studio-' + key);
    if (!el) throw Error(tr('找不到模板字段 ') + key);
    return el;
  };
  const value = (key: string) => field(key).value.trim();

  function metadata() {
    for (const [key, label] of [
      ['name', tr('模板名称')],
      ['category', tr('组件分类')],
      ['author', tr('作者')],
    ] as const) {
      if (!value(key)) {
        tip(tr('请填写{0}。', label), true);
        field(key).focus();
        return;
      }
    }
    if (['favorites', 'recent'].includes(value('category'))) {
      tip(tr('该名称已用于系统分类，请换一个名称。'), true);
      field('category').focus();
      return;
    }
    const tags = [
      ...new Set(
        value('tags')
          .split(/[\s,，、;；]+/)
          .filter(Boolean),
      ),
    ];
    if (tags.length > 64) {
      tip(tr('最多填写 64 个关键词。'), true);
      field('tags').focus();
      return;
    }
    return {
      name: value('name'),
      category: value('category'),
      author: value('author'),
      license: value('license'),
      tags,
    };
  }

  function open() {
    const doc = current();
    const state = getState();
    const pageId = state.activePage;
    const { revision, documentId } = doc;
    const ids = [...state.selected];
    const selected = new Set(ids);
    const nodes = doc.nodes.filter((n) => selected.has(n.id));
    if (!nodes.length) {
      show(
        'packStudio',
        tr('从选区制作插件'),
        `<p>${th('请先在画板上选中一个或多个图形。选中连线两端的图形后，连线也会一并保存。')}</p>`,
        button('close', tr('返回画板'), '', 'primary'),
      );
      return;
    }
    if (nodes.some((n) => n.type === 'core.photo')) {
      show(
        'packStudio',
        tr('从选区制作插件'),
        `<p>${th('模板不包含实验照片。请选择要复用的矢量图形或图表，保留照片请使用完整工程。')}</p>`,
        button('close', tr('返回画板'), '', 'primary'),
      );
      return;
    }
    const edges = doc.edges.filter((e) => selected.has(e.from[0]) && selected.has(e.to[0]));
    const order = doc.order.filter((id) => selected.has(id));
    const categories = new Set([tr('我的模板')]);
    for (const c of state.catalog) {
      if (c.kind === 'template' && c.definition?.category) categories.add(c.definition.category);
    }
    const list = [...categories].map((c) => `<option value="${esc(c)}"></option>`).join('');
    let preview;
    try {
      preview = candidate({ nodes, order, edges, boards: doc.boards });
    } catch (error) {
      tip(error instanceof Error ? error.message : tr('无法预览选区，请检查图形和内部连线。'), true);
      return;
    }
    const snapshots = nodes.filter((n) => n.snapshot).length;
    show(
      'packStudio',
      tr('从选区制作插件'),
      `<section class="pack-studio">
        <figure>
          ${preview}
          <figcaption>${th('{0} 个图形 · {1} 条内部连线{2}', nodes.length, edges.length, snapshots ? tr(' · {0} 个插件快照', snapshots) : '')}</figcaption>
        </figure>
        <div class="studio-fields">
          <label>${th('模板名称')}<input type="text" id="studio-name" required maxlength="100" placeholder="${th('如 双通道采样')}"></label>
          <label>${th('组件分类')}<input type="text" id="studio-category" required maxlength="100" list="studio-categories" value="${th('我的模板')}"></label>
          <datalist id="studio-categories">${list}</datalist>
          <label>${th('作者')}<input type="text" id="studio-author" required maxlength="100" value="${th('本机用户')}"></label>
          <label>${th('授权范围')}<select id="studio-license">
            <option value="LicenseRef-SciDraw-Personal">${th('仅本人复用')}</option>
            <option value="LicenseRef-SciDraw-Team">${th('项目组内共享')}</option>
          </select></label>
        </div>
        <label>${th('搜索关键词（可选）')}<input type="text" id="studio-tags" maxlength="512" placeholder="${th('用逗号或空格分隔')}"></label>
        <p>${th('添加后可以从组件库反复拖入并独立编辑。常规模板适用于 SciDraw 0.8 及以上版本，自定义线宽模板需要 1.0 及以上版本。{0}{1}', nodes.some((n) => n.type === 'core.chart') ? tr('数据图表会包含工程内的表格，需要 1.4 或更高版本。分享前请核对数据。') : '', snapshots ? tr('分享前请确认你有权分发其中的第三方素材。') : '')}</p>
        ${
          nodes.some(
            (node) =>
              node.rotationDeg ||
              ['flipX', 'flipY', 'skewDeg', 'lockAspect'].some((key) => Object.hasOwn(node, key)) ||
              ['gradient', 'shadow', 'opacity', 'radiusMm'].some((key) =>
                Object.hasOwn(node.overrides ?? {}, key),
              ),
          )
            ? `<p>${th('变换、比例锁和外观效果需要 SciDraw 1.6 或更高版本。')}</p>`
            : ''
        }
        ${nodes.some((node) => node.type === 'core.strip' && node.params.labelLocale) ? `<p>${th('标注语言需要 SciDraw 1.5 或更高版本。')}</p>` : ''}
      </section>`,
      cancel() +
        `<button type="button" class="secondary" data-studio="export">${th('{0}导出插件包…', icon('export'))}</button>
         <button type="button" class="primary" data-studio="install">${th('添加到组件库')}</button>`,
    );

    // The scene is rendered by Rust. Frame its actual SVG ink, including
    // text and bends reaching beyond the selected shapes.
    const svg = dlg.querySelector<SVGSVGElement>('.pack-studio figure svg');
    const bounds = svg?.getBBox?.();
    if (svg && bounds?.width && bounds.height) {
      svg.setAttribute('viewBox', [bounds.x, bounds.y, bounds.width, bounds.height].join(' '));
    }
    field('name').focus();
    for (const control of dlg.querySelectorAll<HTMLButtonElement>('[data-studio]')) {
      control.onclick = () => {
        const state = getState();
        if (
          current().documentId !== documentId ||
          current().revision !== revision ||
          state.activePage !== pageId ||
          ids.length !== state.selected.length ||
          ids.some((id, i) => id !== state.selected[i])
        ) {
          tip(tr('画板或选区已变化，请关闭窗口后重新选择图形。'), true);
          return;
        }
        const spec = metadata();
        if (spec) post('createTemplate', { spec, ids, mode: control.dataset.studio, pageId, revision });
      };
    }
  }

  return { open, launchButton };
}
