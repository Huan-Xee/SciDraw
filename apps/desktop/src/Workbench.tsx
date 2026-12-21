import { keyLabel, languages, locale, tr } from './i18n.ts';
import { titleWithKey } from './shortcuts';
import { gridSteps } from './preferences';
import { useWorkbench, type View } from './store';
import { UpdateDialog } from './Updates';

function Glyph({ name, size = 17 }: { name: string; size?: number }) {
  const path = useWorkbench((s) => s.icons[name]);
  return (
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth="1.7"
      aria-hidden="true"
    >
      <path d={path} />
    </svg>
  );
}

interface ToolProps {
  action: string;
  title: string;
  icon?: string;
  active?: boolean;
  disabled?: boolean;
}
function Tool({ action, title, icon = action, active, disabled }: ToolProps) {
  return (
    <button
      type="button"
      data-action={action}
      title={title}
      aria-label={title}
      className={active ? 'icon on' : 'icon'}
      disabled={disabled}
      aria-pressed={active}
    >
      <Glyph name={icon} />
    </button>
  );
}

function Brand() {
  return (
    <button className="brand" title={tr('文件菜单')} data-action="file">
      <svg viewBox="0 0 32 32" aria-hidden="true">
        <path fill="#244DB4" d="M1 20L16 12L31 20L16 29Z" />
        <path fill="#659BFF" stroke="white" d="M1 15L16 7L31 15L16 24Z" />
        <path fill="#2864E5" stroke="white" d="M1 10L16 2L31 10L16 19Z" />
        <path fill="none" stroke="white" strokeWidth="1.5" d="M10 10L16 7L22 10L16 14Z" />
      </svg>
      SciDraw
    </button>
  );
}

function SnapSwitch({ grid = false, enabled }: { grid?: boolean; enabled: boolean }) {
  const title = grid ? tr('网格对齐') : tr('智能对齐');
  const shortcut = keyLabel(grid ? "⌥⌘'" : '⌘;');
  return (
    <button
      className="snap-toggle"
      role="switch"
      aria-checked={enabled}
      aria-label={title}
      data-action={grid ? 'gridSnap' : 'snap'}
      title={title + '  ' + shortcut + tr('  ·  按住 Option 暂停吸附')}
    >
      <Glyph name={grid ? 'grid' : 'smartGuide'} size={16} />
      <span>{title}</span>
      <i aria-hidden="true" />
    </button>
  );
}

function Toolbar({ view }: { view: View }) {
  return (
    <>
      <div className="hgroup">
        <Brand />
        <i className="divider" />
        <button className="filename" data-action="file" title={view.title}>
          <span className="ellipsis">{view.title}</span>
          <Glyph name="down" size={13} />
        </button>
        <Tool action="save" title={tr('保存工程  ⌘S')} />
        <i className="divider" />
        <Tool
          action="undo"
          title={view.undo ? tr('撤销  ⌘Z') : tr('暂无可撤销的修改')}
          disabled={!view.undo}
        />
        <Tool
          action="redo"
          title={view.redo ? tr('重做  ⇧⌘Z') : tr('暂无可重做的修改')}
          disabled={!view.redo}
        />
      </div>
      <div className="tools">
        <Tool
          action="pointer"
          title={titleWithKey(view.keys, 'pointer', tr('选择'))}
          active={view.tool === 'pointer'}
        />
        <Tool
          action="hand"
          title={titleWithKey(view.keys, 'hand', tr('平移画布'))}
          active={view.tool === 'hand'}
        />
        <i className="divider" />
        <Tool action="shape" title={titleWithKey(view.keys, 'shape', tr('插入矩形'))} />
        <Tool action="text" title={titleWithKey(view.keys, 'text', tr('插入文字'))} />
        <Tool action="math" title={titleWithKey(view.keys, 'math', tr('插入公式'))} />
        <Tool
          action="connect"
          title={titleWithKey(view.keys, 'connect', tr('连接两个端口'))}
          active={view.tool === 'connect'}
        />
        <Tool action="arrange" title={titleWithKey(view.keys, 'arrange', tr('编组与智能排版'))} />
        <i className="divider" />
        <SnapSwitch enabled={view.smart} />
        <SnapSwitch grid enabled={view.grid} />
        <button
          data-action="gridSettings"
          className="icon"
          title={tr('标尺与网格设置')}
          aria-label={tr('标尺与网格设置')}
          aria-controls="grid-popover"
          aria-expanded={false}
        >
          <Glyph name="lattice" />
          <Glyph name="down" size={12} />
        </button>
      </div>
      <div className="header">
        <button className="padded" data-action="workshop" title={tr('科研工具')} aria-label={tr('科研工具')}>
          <Glyph name="workshop" />
          <span>{tr('科研')}</span>
        </button>
        <Tool action="agent" title={tr('外部 Agent')} active={view.agent} />
        <Tool action="plugins" title={tr('插件管理')} icon="plugin" />
        <i className="divider" />
        <button data-action="check" className="padded" title={tr('检查')} aria-label={tr('检查')}>
          <Glyph name="check" />
          <span>{tr('检查')}</span>
        </button>
        <button
          data-action="export"
          className="primary"
          title={tr('导出图稿  ⇧⌘E')}
          aria-label={tr('导出图稿')}
        >
          <Glyph name="export" />
          <span>{tr('导出')}</span>
        </button>
      </div>
    </>
  );
}

function AgentStatus({ view }: { view: View }) {
  const waiting = view.pending + view.proposals;
  let label = view.agent ? tr('等待配对') : tr('未连接');
  if (view.canWriteFiles) label = tr('已授权 {0} · 可写文件', view.valid);
  else if (view.canCreateProjects) label = tr('已授权 {0} · 可新建工程', view.valid);
  else if (view.valid) label = tr('已授权 {0} · 仅限选区', view.valid);
  if (waiting) {
    const prompt = tr('待确认 {0} 项', waiting);
    label = view.canWriteFiles || view.canCreateProjects ? prompt + ' · ' + label : prompt;
  }
  return (
    <>
      <button data-action="agent" title={`Agent ${label}`}>
        <i className={'statusDot ' + (waiting ? 'pending' : view.valid ? 'active' : '')} />
        Agent <span className="ellipsis">{label}</span>
      </button>
      {view.agent && (
        <button data-action="off" className="danger" title={tr('断开全部连接')}>
          {tr('断开')}
        </button>
      )}
    </>
  );
}

function Scale() {
  const zoom = useWorkbench((s) => s.zoom);
  return (
    <button data-action="actual" id="scale" title={tr('还原实际尺寸')}>
      {zoom}%
    </button>
  );
}

function LanguagePicker() {
  const label = tr('界面语言');
  return (
    <label className="language-picker" title={label + ' · ' + languages[locale()]}>
      <Glyph name="globe" size={16} />
      <span aria-hidden="true">
        {locale() === 'zh-CN' ? '简' : locale() === 'zh-Hant' ? '繁' : locale().toUpperCase()}
      </span>
      <Glyph name="down" size={12} />
      <select
        id="ui-language"
        aria-label={label}
        value={locale()}
        onChange={(event) => window.scidrawCanvas.command('language.' + event.currentTarget.value)}
      >
        {Object.entries(languages).map(([id, name]) => (
          <option key={id} lang={id} value={id}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}

function Status({ view }: { view: View }) {
  return (
    <>
      <Tool action="left" title={tr('显示或隐藏组件栏')} />
      <button className="pages-open" data-action="pages" title={tr('管理画板')}>
        <Glyph name="pages" size={15} />
        <span>{tr('画板')}</span>{' '}
        {Math.max(
          0,
          view.pages.findIndex((p) => p.id === view.activePage),
        ) + 1}{' '}
        / {view.pages.length || 1}
        <Glyph name="down" size={12} />
      </button>
      <Tool action="pageAdd" title={tr('新建画板')} icon="plus" />
      <i className="divider" />
      <span>{tr('选中 {0} 项', view.selection)}</span>
      <span className="wide">
        {' '}
        {tr('· 修订')} {view.revision}
      </span>
      <i className="divider" />
      <button data-action="save" title={view.filename}>
        {view.dirty ? tr('● 未保存') : view.filename ? tr('已保存') : tr('未存盘')}
      </button>
      <div className="grow" />
      <AgentStatus view={view} />
      <i className="divider" />
      <Tool action="minus" title={tr('缩小')} />
      <Scale />
      <Tool action="plus" title={tr('放大')} />
      <button data-action="fit" title={tr('适合窗口  ⌘0')} aria-label={tr('适合窗口')}>
        <Glyph name="fit" />
        <span>{tr('适合窗口')}</span>
      </button>
      <Tool action="right" title={tr('显示或隐藏属性栏')} />
      <LanguagePicker />
      <Tool action="settings" title={tr('设置') + keyLabel('  ⌘,')} />
      <Tool action="help" title={tr('入门与快捷键')} />
    </>
  );
}

function FileItem({
  action,
  label,
  shortcut,
  icon = action,
}: {
  action: string;
  label: string;
  shortcut?: string;
  icon?: string;
}) {
  return (
    <button data-action={action} title={label}>
      <Glyph name={icon} />
      {label}
      <small>{shortcut && keyLabel(shortcut)}</small>
    </button>
  );
}

function FileMenu() {
  return (
    <div id="menu" hidden>
      <FileItem action="new" label={tr('新建图稿')} shortcut="⌘N" />
      <FileItem action="open" label={tr('打开工程')} shortcut="⌘O" />
      <FileItem action="save" label={tr('保存工程')} shortcut="⌘S" />
      <FileItem action="saveAs" label={tr('另存为')} shortcut="⇧⌘S" icon="save" />
      <FileItem action="fork" label={tr('保存独立副本')} icon="save" />
      <hr />
      <FileItem action="rename" label={tr('修改名称')} icon="edit" />
      <FileItem action="pages" label={tr('管理画板')} />
      <FileItem action="workshop" label={tr('科研工具')} />
      <FileItem action="importFigure" label={tr('导入 SVG / draw.io')} icon="open" />
      <FileItem action="export" label={tr('导出图稿')} shortcut="⇧⌘E" />
      <hr />
      <FileItem action="settings" label={tr('设置…')} shortcut="⌘," />
      <FileItem action="help" label={tr('快捷键和入门')} />
    </div>
  );
}

function GridPreferences() {
  // GridView.controls restores these inputs from the native preference event.
  return (
    <div id="grid-popover" role="group" aria-labelledby="grid-title" hidden>
      <strong id="grid-title">{tr('标尺、参考线与网格')}</strong>
      <label>
        <input id="rulers-visible" type="checkbox" />
        {tr('显示标尺')}
        <kbd>{keyLabel('⌘R')}</kbd>
      </label>
      <label>
        <input id="guides-visible" type="checkbox" defaultChecked />
        {tr('显示参考线')}
      </label>
      <div className="guide-actions">
        <button data-action="guideAdd">{tr('添加参考线')}</button>
        <button data-action="guideClear">{tr('清空参考线')}</button>
      </div>
      <label>
        <input id="grid-visible" type="checkbox" />
        {tr('显示网格')}
        <kbd>{keyLabel("⌘'")}</kbd>
      </label>
      <label>
        {tr('网格间距')}
        <select id="grid-step">
          {gridSteps.map((step) => (
            <option key={step} value={step}>
              {step} mm
            </option>
          ))}
        </select>
      </label>
      <p>
        {tr('从标尺拖出参考线，双击改位置，拖出画板删除。')}
        <br />
        {tr('智能对齐可吸附参考线，网格对齐以选区左上角为准。')}
        <br />
        {tr('按住 Option 可临时自由拖动。')}
      </p>
    </div>
  );
}

function Desk() {
  return (
    <div id="desk" tabIndex={0} aria-label={tr('科研绘图画布')}>
      <div id="board">
        <div id="caption" />
        <div id="paper-grid" aria-hidden="true" hidden />
        <div id="reference-lines" />
        <svg xmlns="http://www.w3.org/2000/svg" id="canvas" aria-label={tr('画板 01')} />
      </div>
      {['x', 'y'].map((axis) => (
        <div
          key={axis}
          id={'ruler-' + axis}
          className="ruler"
          aria-hidden="true"
          title={axis === 'x' ? tr('向下拖出水平参考线') : tr('向右拖出垂直参考线')}
          hidden
        >
          <svg />
          <i />
          <b hidden />
        </div>
      ))}
      <button id="ruler-corner" data-action="gridCorner" title={tr('标尺与网格设置')} hidden>
        mm
      </button>
      <div id="hint" hidden />
    </div>
  );
}

function PageTabs({ view }: { view: View }) {
  if (view.pages.length <= 1) return null;
  return (
    <div className="page-tabs" role="group" aria-label={tr('画板切换')}>
      <div className="page-list">
        {view.pages.map((page) => (
          <button
            key={page.id}
            data-action="pageSwitch"
            data-page={page.id}
            aria-current={view.activePage === page.id ? 'page' : undefined}
            title={page.name + ' · ' + page.widthMm + ' × ' + page.heightMm + ' mm'}
          >
            <span className="ellipsis">{page.name}</span>
          </button>
        ))}
      </div>
      <Tool action="pageAdd" title={tr('新建画板')} icon="plus" />
      <Tool action="pages" title={tr('管理画板')} icon="more" />
    </div>
  );
}

function Startup() {
  const failure = useWorkbench((s) => s.failure);
  return (
    <div className="startup" role={failure ? 'alert' : 'status'}>
      {failure ? (
        <>
          <h2>{tr('无法启动绘图工作台')}</h2>
          <p>{failure}</p>
          <button className="primary" onClick={() => location.reload()}>
            {tr('重新加载')}
          </button>
        </>
      ) : (
        <strong>{tr('正在打开 SciDraw…')}</strong>
      )}
    </div>
  );
}

// The gesture layer owns the canvas and the inside of the two panel sections.
// Preserve their DOM identity across tool changes, pan, zoom and Rust snapshots.
export function Workbench() {
  const view = useWorkbench((s) => s.view);
  return (
    <>
      <header id="bar">{view && <Toolbar view={view} />}</header>
      <main>
        <aside id="left">
          <nav aria-label={tr('组件与图层')}>
            <button data-action="library" className={view?.slot === 'library' ? 'tab' : ''}>
              {tr('组件库')}
            </button>
            <button data-action="layers" className={view?.slot === 'layers' ? 'tab' : ''}>
              {tr('图层')}
            </button>
            <Tool action="left" title={tr('收起组件栏')} />
          </nav>
          <section />
          <div className="resize" />
        </aside>
        <div id="stage">
          <Desk />
          {view && <PageTabs view={view} />}
        </div>
        <aside id="right">
          <nav aria-label={tr('属性与变更')}>
            <button data-action="props" className={view?.panel === 'props' ? 'tab' : ''}>
              {tr('属性')}
            </button>
            <button data-action="history" className={view?.panel === 'history' ? 'tab' : ''}>
              {tr('变更')}
              {view?.proposals ? ' · ' + view.proposals : ''}
            </button>
            <Tool action="right" title={tr('收起属性栏')} />
          </nav>
          <section />
          <div className="resize" />
        </aside>
      </main>
      <footer>{view && <Status view={view} />}</footer>
      <FileMenu />
      <GridPreferences />
      <dialog id="dialog" />
      {view && <UpdateDialog />}
      <div id="toast" role="status" hidden />
      {!view && <Startup />}
    </>
  );
}
