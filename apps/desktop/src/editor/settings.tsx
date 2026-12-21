import { useEffect, useRef, useState, type ReactNode } from 'react';
import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { ShortcutSettings } from './shortcut-settings';
import { CheckUpdatesButton } from '../Updates';
import { languages, locale, tr } from '../i18n.ts';
import { gridSteps, type AppPreferences } from '../preferences';
import { dlg, iconPaths } from './elements';
import { dialogType, mountPage, onDismiss, post, state, tip } from './session';

type Page = 'general' | 'canvas' | 'export' | 'ai' | 'keys';
type Field = 'widthMm' | 'heightMm' | 'textModel' | 'visionModel' | 'textPort' | 'visionPort';
type Preference = Omit<AppPreferences, 'version' | 'automaticLanguage' | 'compact'>;
let root: Root | undefined;
let lastPage: Page = 'general';

// The native peer owns all values. Sending only changed fields avoids
// overwriting an intervening toolbar shortcut or another input's blur.
function change(patch: Partial<Preference>) {
  post('editorPrefs', { patch });
}
function jump(name: 'agent' | 'help' | 'plugins') {
  dlg.close();
  queueMicrotask(() => window.scidrawCanvas.command(name));
}
function SymbolIcon({ name, size = 17 }: { name: string; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor"
      strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={iconPaths[name]} />
    </svg>
  );
}
function Group({ title, note, children }: { title?: string; note?: string; children: ReactNode }) {
  return (
    <div className="pref-group">
      {title && <h3>{title}</h3>}
      <div className="pref-box">{children}</div>
      {note && <div className="pref-note">{note}</div>}
    </div>
  );
}
function Row({ label, note, children }: { label: string; note?: string; children: ReactNode }) {
  return (
    <div className="pref-row">
      <div className="pref-copy"><strong>{label}</strong>{note && <span>{note}</span>}</div>
      {children}
    </div>
  );
}
function Toggle({ id, label, note, checked, update }: {
  id: string; label: string; note?: string; checked: boolean; update: (on: boolean) => void;
}) {
  return (
    <Row label={label} note={note}>
      <button type="button" role="switch" aria-checked={checked} aria-label={label}
        className="pref-switch" data-pref={id} onClick={() => update(!checked)}><i /></button>
    </Row>
  );
}

// A partial value stays in the input until Enter or blur. Invalid entries
// never reach preferences, even if the user switches panes while typing.
function FieldInput({ field, label, value, placeholder }: {
  field: Field; label: string; value: number | string; placeholder?: string;
}) {
  const [draft, setDraft] = useState(String(value));
  useEffect(() => { setDraft(String(value)); }, [value]);
  const mm = field === 'widthMm' || field === 'heightMm';
  const numeric = typeof value === 'number';
  const port = numeric && !mm;
  function save(el: HTMLInputElement) {
    const parsed = numeric ? el.valueAsNumber : el.value.trim();
    if (typeof parsed === 'string' && /\p{Cc}/u.test(parsed)) {
      setDraft(String(value));
      tip(tr('模型名不能包含控制字符。'), true);
      return;
    }
    const valid = numeric
      ? Number.isFinite(el.valueAsNumber) && el.validity.valid
      : el.value.length <= 120 && new TextEncoder().encode(el.value.trim()).length <= 180;
    if (!valid) {
      setDraft(String(value));
      tip(mm ? tr('尺寸应为 10 至 1000 mm，最多一位小数。') :
        port ? tr('端口应为 1 至 65535 的整数。') : tr('模型名称过长。'), true);
      return;
    }
    tip('');
    setDraft(String(parsed));
    if (parsed !== value) change({ [field]: parsed });
  }
  return <input data-pref={field} type={numeric ? 'number' : 'text'} aria-label={label}
    required={numeric} min={mm ? 10 : port ? 1 : undefined}
    max={mm ? 1000 : port ? 65535 : undefined}
    step={mm ? 0.1 : port ? 1 : undefined} maxLength={numeric ? undefined : 120}
    value={draft} placeholder={placeholder} spellCheck={false} autoComplete="off"
    onChange={event => setDraft(event.currentTarget.value)}
    onBlur={event => save(event.currentTarget)}
    onKeyDown={event => {
      if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
        event.preventDefault();
        event.currentTarget.blur();
      }
    }} />;
}

function MiniEditor({ dark = false }: { dark?: boolean }) {
  return (
    <svg viewBox="0 0 160 82" preserveAspectRatio="none" aria-hidden="true" className={dark ? 'mini-dark' : ''}>
      <rect width="160" height="82" fill={dark ? '#1b202b' : '#e6ecf5'} />
      <rect width="160" height="15" fill={dark ? '#343b4b' : '#fff'} />
      <rect y="16" width="29" height="66" fill={dark ? '#2b3241' : '#f9fbff'} />
      <g fill={dark ? '#8795ac' : '#b4c2d7'}>
        <circle cx="7" cy="7.5" r="2.1" /><circle cx="14" cy="7.5" r="2.1" /><circle cx="21" cy="7.5" r="2.1" />
        <rect x="6" y="37" width="17" height="3" rx="1.5" /><rect x="6" y="46" width="12" height="3" rx="1.5" />
        <rect x="6" y="55" width="15" height="3" rx="1.5" />
      </g>
      <rect x="5" y="23" width="19" height="7" rx="2" fill="#4d80ef" />
      <rect x="133" y="4" width="21" height="7" rx="2" fill="#4578e8" />
      <rect x="46" y="25" width="96" height="48" rx="2.5" fill={dark ? '#353e51' : '#fff'} />
      <path d="M55 36H133M55 48H133M55 60H133" stroke={dark ? '#536079' : '#e6ebf5'} strokeWidth="1" />
      <path d="M56 61L73 49L88 54L103 40L116 46L132 34V64H56Z" fill="#568bed" opacity=".17" />
      <g stroke={dark ? '#8cb9ff' : '#356ddd'} strokeWidth="2" fill="none" strokeLinejoin="round">
        <path d="M56 61L73 49L88 54L103 40L116 46L132 34" />
        <circle cx="103" cy="40" r="2.8" fill={dark ? '#353e51' : '#fff'} />
      </g>
    </svg>
  );
}

function General({ prefs }: { prefs: AppPreferences }) {
  const themes = [['system', tr('跟随系统')], ['light', tr('浅色')], ['dark', tr('深色')]] as const;
  return <>
    <div className="pref-group">
      <h3>{tr('外观')}</h3>
      <div className="pref-choices" role="radiogroup" aria-label={tr('外观')}>
        {themes.map(([key, title]) =>
          <label className="pref-choice" key={key}>
            <input type="radio" name="pref-theme" value={key} checked={prefs.theme === key}
              onChange={() => change({ theme: key })} />
            <span className="pref-preview">
              <MiniEditor dark={key === 'dark'} />
              {key === 'system' && <MiniEditor dark />}
            </span>
            <span>{title}</span>
          </label>
        )}
      </div>
    </div>
    <Group>
      <Row label={tr('软件更新')} note={tr('启动时向 GitHub 检查新版本。手动检查可查看已跳过的版本。')}>
        <CheckUpdatesButton />
      </Row>
      <Row label={tr('界面语言')} note={tr('切换语言会保留图稿中的原文。')}>
        <select data-pref="language" aria-label={tr('界面语言')}
          value={prefs.automaticLanguage ? 'system' : locale()}
          onChange={e => post('language', { language: e.currentTarget.value })}>
          <option value="system">{tr('跟随系统')}</option>
          {Object.entries(languages).map(([code, name]) =>
            <option key={code} lang={code} value={code}>{name}</option>)}
        </select>
      </Row>
      <Row label={tr('启动时')} note={tr('打开文件或恢复图稿时，会优先显示该图稿。')}>
        <select data-pref="startup" aria-label={tr('启动时')} value={prefs.startup}
          onChange={e => change({ startup: e.currentTarget.value === 'blank' ? 'blank' : 'sample' })}>
          <option value="sample">{tr('示例图稿')}</option>
          <option value="blank">{tr('空白图稿')}</option>
        </select>
      </Row>
      <Toggle id="compact" label={tr('紧凑窗口')} checked={prefs.compact}
        note={tr('缩小工作窗口，保持画板和导出尺寸不变。')}
        update={enabled => post('compact', { enabled })} />
    </Group>
  </>;
}

function Canvas({ prefs }: { prefs: AppPreferences }) {
  const grid = state.gridPrefs;
  return <>
    <Group>
      <Row label={tr('新建画板尺寸')}>
        <div className="pref-size">
          <FieldInput field="widthMm" label={tr('宽度 · mm')} value={prefs.widthMm} />
          <span>×</span>
          <FieldInput field="heightMm" label={tr('高度 · mm')} value={prefs.heightMm} />
          <span>mm</span>
        </div>
      </Row>
    </Group>
    <Group>
      <Toggle id="quickbar" label={tr('浮动工具栏')} note={tr('选中对象时，在旁边显示常用操作。')}
        checked={prefs.quickbar} update={quickbar=>change({quickbar})}/>
    </Group>
    <Group title={tr('标尺与网格')}>
      <Toggle id="rulers" label={tr('显示标尺')} checked={grid.rulers} update={rulers => post('gridPrefs', { rulers })} />
      <Toggle id="visible" label={tr('显示网格')} checked={grid.visible} update={visible => post('gridPrefs', { visible })} />
      <Row label={tr('网格间距')}>
        <select aria-label={tr('网格间距')} data-pref="step" value={grid.step}
          onChange={e => post('gridPrefs', { step: Number(e.currentTarget.value) })}>
          {gridSteps.map(step => <option key={step} value={step}>{step} mm</option>)}
        </select>
      </Row>
    </Group>
    <Group title={tr('拖动对齐')} note={tr('按住 Option 可临时自由拖动。')}>
      <Toggle id="smart" label={tr('智能对齐')} checked={state.snapEnabled}
        update={enabled => post('snap', { enabled })} />
      <Toggle id="snap" label={tr('网格对齐')} checked={grid.snap} update={snap => post('gridPrefs', { snap })} />
    </Group>
  </>;
}

function ExportPage({ prefs }: { prefs: AppPreferences }) {
  const choices = [
    ['pdf', 'PDF', tr('矢量文档')],
    ['svg', 'SVG', tr('矢量图形')],
    ['png', 'PNG', tr('位图')],
  ] as const;
  return <>
    <div className="pref-group">
      <h3>{tr('默认导出格式')}</h3>
      <div className="pref-choices" role="radiogroup" aria-label={tr('默认导出格式')}>
        {choices.map(([key, label, text]) =>
          <label className="pref-choice" key={key}>
            <input type="radio" name="pref-format" value={key} checked={prefs.exportFormat === key}
              onChange={() => change({ exportFormat: key })} />
            <span className="pref-file" data-format={key}>
              <svg viewBox="0 0 42 50" width="42" height="50" fill="none" aria-hidden="true">
                <path d="M8 1H26L39 14V44Q39 49 34 49H8Q3 49 3 44V6Q3 1 8 1Z" fill="currentColor" opacity=".1" />
                <path d="M8 1H26L39 14V44Q39 49 34 49H8Q3 49 3 44V6Q3 1 8 1ZM26 1V10Q26 14 30 14H39"
                  stroke="currentColor" strokeWidth="1.5" />
              </svg>
              <b>{label}</b>
            </span>
            <span>{text}</span>
          </label>
        )}
      </div>
    </div>
    <Group note={tr('仅用于桌面导出。每次导出时仍可更改格式和分辨率。')}>
      <Row label={tr('PNG 分辨率')} note={tr('分辨率越高，文件和内存占用通常越大。')}>
        <select data-pref="pngPpi" aria-label={tr('PNG 分辨率')} value={prefs.pngPpi}
          onChange={e => change({ pngPpi: e.currentTarget.value === '300' ? 300 : 600 })}>
          <option value="300">300 ppi</option>
          <option value="600">600 ppi</option>
        </select>
      </Row>
    </Group>
  </>;
}

function Connections({ prefs }: { prefs: AppPreferences }) {
  const active = state.access.filter(a => a.valid).length;
  const waiting = state.pending.length + state.proposals.length;
  const summary = !state.enabled ? tr('未连接') : waiting ? tr('待确认 {0} 项', waiting) :
    active ? tr('已连接 {0} 个客户端', active) : tr('等待配对');
  return <>
    <Group title={tr('本机模型')} note={tr('只保存模型名和端口。手动发起生成或识图时才会向 127.0.0.1 发送内容。')}>
      <div className="pref-models">
        <div className="pref-model-head"><span /><span>{tr('模型名')}</span><span>{tr('端口')}</span></div>
        {([['text', tr('论文绘图')], ['vision', tr('论文识图')]] as const).map(([key, label]) => (
          <div key={key}>
            <strong>{label}</strong>
            <FieldInput field={`${key}Model`} value={prefs[`${key}Model`]}
              label={label + ' · ' + tr('模型名')} placeholder={tr('可选')} />
            <FieldInput field={`${key}Port`} value={prefs[`${key}Port`]} label={label + ' · ' + tr('端口')} />
          </div>
        ))}
      </div>
    </Group>
    <Group title={tr('外部 Agent')} note={tr('桥接在启动时保持关闭。授权和输出文件夹仅对当前连接有效。')}>
      <div className="pref-row">
        <div className="pref-copy">
          <strong>MCP / CLI</strong>
          <span><i className={'statusDot ' + (waiting ? 'pending' : state.enabled ? 'active' : '')} /> {summary}</span>
        </div>
        <div className="pref-buttons">
          <button type="button" className="secondary" data-pref="copy" onClick={() => post('copy')}>
            <SymbolIcon name="duplicate" size={14} />{tr('复制配置')}
          </button>
          <button type="button" className="secondary" data-pref="agent" onClick={() => jump('agent')}>
            {tr('连接与权限')}<SymbolIcon name="next" size={13} />
          </button>
        </div>
      </div>
    </Group>
  </>;
}

function Settings() {
  const prefs = state.appPrefs;
  const tabs = [
    ['general', 'settings', tr('通用')],
    ['canvas', 'lattice', tr('画布与对齐')],
    ['export', 'export', tr('导出')],
    ['ai', 'agent', tr('AI 与连接')],
    ['keys', 'keyboard', tr('快捷键')],
  ] as const;
  const [page, setPage] = useState<Page>(lastPage);
  const [confirm, setConfirm] = useState(false);
  const content = useRef<HTMLDivElement>(null);
  const rail = useRef<HTMLDivElement>(null);
  const index = tabs.findIndex(row => row[0] === page);
  const pending = state.pending.length + state.proposals.length;

  function select(next: Page) {
    lastPage = next;
    setPage(next);
    setConfirm(false);
    if (content.current) content.current.scrollTop = 0;
    const problem = dlg.querySelector('#problem');
    if (problem) problem.textContent = '';
  }
  return (
    <div className="prefs" onPointerDownCapture={event => {
      // On Mac, clicking a button need not move keyboard focus out of a
      // field. Commit before navigating or unmounting the active pane.
      const field = document.activeElement;
      if (field instanceof HTMLInputElement && field !== event.target && field.hasAttribute('data-pref')) {
        field.blur();
      }
    }} onKeyDown={e => {
      if (confirm && e.key === 'Escape') {
        e.preventDefault(); e.stopPropagation(); setConfirm(false);
      }
    }}>
      <div className="pref-sidebar">
        <div className="pref-brand">
          <svg viewBox="0 0 32 32" width="26" height="26" aria-hidden="true">
            <path fill="#244db4" d="M1 20 16 12 31 20 16 29Z" />
            <path fill="#659bff" stroke="white" d="M1 15 16 7 31 15 16 24Z" />
            <path fill="#2864e5" stroke="white" d="M1 10 16 2 31 10 16 19Z" />
            <path fill="none" stroke="white" strokeWidth="1.5" d="M10 10 16 7 22 10 16 14Z" />
          </svg>
          <h2 id="settings-title">{tr('设置')}</h2>
        </div>
        <div className="pref-nav" role="tablist" aria-orientation="vertical" aria-label={tr('设置')}
          ref={rail} onKeyDown={event => {
            const n = tabs.length;
            const i = ({ ArrowDown: (index+1)%n, ArrowUp: (index+n-1)%n, Home: 0, End: n-1 } as Record<string,number>)[event.key];
            if (typeof i !== 'number') return;
            event.preventDefault();
            select(tabs[i]![0]);
            rail.current?.querySelectorAll('button')[i]?.focus();
          }}>
          {tabs.map(([id, icon, name]) => (
            <button type="button" role="tab" id={'settings-tab-'+id} aria-selected={page === id}
              tabIndex={page === id ? 0 : -1} aria-controls="settings-content" data-section={id}
              key={id} onClick={() => select(id)}>
              <SymbolIcon name={icon} /><span>{name}</span>
              {id === 'ai' && pending > 0 && <b>{pending}</b>}
            </button>
          ))}
        </div>
        <div className="pref-links">
          <button type="button" data-pref="plugins" onClick={() => jump('plugins')}>
            <SymbolIcon name="plugin" size={16} /><span>{tr('管理插件')}</span><SymbolIcon name="next" size={13}/>
          </button>
          <button type="button" data-pref="help" onClick={() => jump('help')}>
            <SymbolIcon name="help" size={16} /><span>{tr('绘图入门')}</span><SymbolIcon name="next" size={13}/>
          </button>
        </div>
        <div className="pref-version">SciDraw {prefs.version}</div>
      </div>
      <div className="pref-main">
        <div className="pref-top">
          <h2>{tabs[index]![2]}</h2>
          <button type="button" className="icon" aria-label={tr('关闭')} title={tr('关闭') + '  Esc'}
            data-action="close"><SymbolIcon name="close" size={18} /></button>
        </div>
        <div ref={content} className="pref-scroll" role="tabpanel" tabIndex={0}
          id="settings-content" aria-labelledby={'settings-tab-'+page}>
          {page === 'general' && <General prefs={prefs} />}
          {page === 'canvas' && <Canvas prefs={prefs} />}
          {page === 'export' && <ExportPage prefs={prefs} />}
          {page === 'ai' && <Connections prefs={prefs} />}
          {page === 'keys' && <ShortcutSettings bindings={prefs.shortcuts??{}} save={shortcuts=>change({shortcuts})}/>}
        </div>
        <div id="problem" role="alert" />
        <div className="pref-bottom">
          {confirm ? <>
            <span role="alert">{tr('恢复所有设置？语言、图稿、收藏和当前连接保持不变。')}</span>
            <button type="button" className="secondary" data-pref="cancel" onClick={() => setConfirm(false)}>{tr('取消')}</button>
            <button type="button" className="primary" data-pref="confirm" onClick={() => {
              post('restoreSettings');
              setConfirm(false);
            }}>{tr('确认恢复')}</button>
          </> : <>
            <button type="button" className="pref-reset" data-pref="reset" onClick={() => setConfirm(true)}>
              <SymbolIcon name="undo" size={15} />{tr('恢复默认设置')}
            </button>
            <span className="pref-auto">{tr('更改自动保存到本机')}</span>
            <button type="button" className="primary" data-pref="done" onClick={() => dlg.close()}>{tr('完成')}</button>
          </>}
        </div>
      </div>
    </div>
  );
}

export function openSettings() {
  const panel = mountPage('settings');
  const current = createRoot(panel);
  root = current;
  onDismiss(() => {
    root = undefined;
    current.unmount();
  });
  flushSync(() => current.render(<Settings />));
  dlg.showModal();
}
export function refreshSettings() {
  if (dlg.open && dialogType === 'settings') root?.render(<Settings />);
}
