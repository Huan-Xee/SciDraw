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
  const launchButton = () => button('packStudio', '从选区制作插件', 'plugin');
  const field = (key: string) => {
    const el = dlg.querySelector<HTMLInputElement | HTMLSelectElement>('#studio-' + key);
    if (!el) throw Error('找不到模板字段 ' + key);
    return el;
  };
  const value = (key: string) => field(key).value.trim();

  function metadata() {
    for (const [key, label] of [
      ['name', '模板名称'],
      ['category', '组件分类'],
      ['author', '作者'],
    ] as const) {
      if (!value(key)) {
        tip('请填写' + label + '。', true);
        field(key).focus();
        return;
      }
    }
    if (['favorites', 'recent'].includes(value('category'))) {
      tip('该名称已用于系统分类，请换一个名称。', true);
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
      tip('最多填写 64 个关键词。', true);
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
        '从选区制作插件',
        '<p>请先在画板上选中一个或多个图形。选中连线两端的图形后，连线也会一并保存。</p>',
        button('close', '返回画板', '', 'primary'),
      );
      return;
    }
    if (nodes.some((n) => n.type === 'core.photo')) {
      show(
        'packStudio',
        '从选区制作插件',
        '<p>模板不包含实验照片。请选择要复用的矢量图形或图表，保留照片请使用完整工程。</p>',
        button('close', '返回画板', '', 'primary'),
      );
      return;
    }
    const edges = doc.edges.filter((e) => selected.has(e.from[0]) && selected.has(e.to[0]));
    const order = doc.order.filter((id) => selected.has(id));
    const categories = new Set(['我的模板']);
    for (const c of state.catalog) {
      if (c.kind === 'template' && c.definition?.category) categories.add(c.definition.category);
    }
    const list = [...categories].map((c) => `<option value="${esc(c)}"></option>`).join('');
    let preview;
    try {
      preview = candidate({ nodes, order, edges, boards: doc.boards });
    } catch (error) {
      tip(error instanceof Error ? error.message : '无法预览选区，请检查图形和内部连线。', true);
      return;
    }
    const snapshots = nodes.filter((n) => n.snapshot).length;
    show(
      'packStudio',
      '从选区制作插件',
      `<section class="pack-studio">
        <figure>
          ${preview}
          <figcaption>${nodes.length} 个图形 · ${edges.length} 条内部连线${snapshots ? ` · ${snapshots} 个插件快照` : ''}</figcaption>
        </figure>
        <div class="studio-fields">
          <label>模板名称<input type="text" id="studio-name" required maxlength="100" placeholder="如 双通道采样"></label>
          <label>组件分类<input type="text" id="studio-category" required maxlength="100" list="studio-categories" value="我的模板"></label>
          <datalist id="studio-categories">${list}</datalist>
          <label>作者<input type="text" id="studio-author" required maxlength="100" value="本机用户"></label>
          <label>授权范围<select id="studio-license">
            <option value="LicenseRef-SciDraw-Personal">仅本人复用</option>
            <option value="LicenseRef-SciDraw-Team">项目组内共享</option>
          </select></label>
        </div>
        <label>搜索关键词（可选）<input type="text" id="studio-tags" maxlength="512" placeholder="用逗号或空格分隔"></label>
        <p>添加后可以从组件库反复拖入并独立编辑。常规模板适用于 SciDraw 0.8 及以上版本，自定义线宽模板需要 1.0 及以上版本。${nodes.some((n) => n.type === 'core.chart') ? '数据图表会包含工程内的表格，需要 1.4 或更高版本。分享前请核对数据。' : ''}${snapshots ? '分享前请确认你有权分发其中的第三方素材。' : ''}</p>
      </section>`,
      cancel() +
        `<button type="button" class="secondary" data-studio="export">${icon('export')}导出插件包…</button>
         <button type="button" class="primary" data-studio="install">添加到组件库</button>`,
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
          tip('画板或选区已变化，请关闭窗口后重新选择图形。', true);
          return;
        }
        const spec = metadata();
        if (spec) post('createTemplate', { spec, ids, mode: control.dataset.studio, pageId, revision });
      };
    }
  }

  return { open, launchButton };
}
