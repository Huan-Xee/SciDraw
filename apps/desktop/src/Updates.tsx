import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { create } from 'zustand';
import { isWindows, tr } from './i18n.ts';

type Choice = 'skip' | 'today' | 'install';
interface Status {
  checking: boolean;
  offer?: { version: string; manual: boolean };
}
const useUpdates = create<Status>(() => ({ checking: false }));

// Compute the user's calendar day again at click time. A dialog can stay
// open across local midnight, including on days with a daylight saving change.
function localDay() {
  const date = new Date();
  return [date.getFullYear(), date.getMonth() + 1, date.getDate()]
    .map(n => String(n).padStart(2, '0')).join('-');
}

export async function checkUpdates(manual: boolean) {
  const { checking, offer } = useUpdates.getState();
  if (checking) return;
  if (offer) {
    if (manual) useUpdates.setState({ offer: { ...offer, manual } });
    return;
  }
  useUpdates.setState({ checking: true });
  try {
    const version = await invoke<string | null>('check_update', { manual, today: localDay() });
    if (version) useUpdates.setState({ offer: { version, manual } });
    else if (manual) window.scidrawCanvas.tip(tr('当前系统暂无可用更新。'));
  } catch {
    if (manual) window.scidrawCanvas.tip(tr('无法检查更新，请检查网络后重试。'), true);
  } finally {
    useUpdates.setState({ checking: false });
  }
}

export function CheckUpdatesButton() {
  const checking = useUpdates(s => s.checking);
  return <button type="button" className="secondary" data-pref="updates" disabled={checking}
    onClick={() => void checkUpdates(true)}>{checking ? tr('正在检查…') : tr('检查更新')}</button>;
}

export function UpdateDialog() {
  const offer = useUpdates(s => s.offer);
  const popup = useRef<HTMLDialogElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    const dialog = popup.current;
    if (!offer || !dialog) return;
    setError('');
    let timer: number;
    const showWhenIdle = () => {
      // Never replace an existing dialog, take focus during a drag or blur an
      // input that would commit an edit just because a startup check finished.
      if (!offer.manual && document.querySelector(
        'dialog[open], input:focus, textarea:focus, select:focus, [contenteditable]:focus, :active:not(html):not(body)',
      )) {
        timer = window.setTimeout(showWhenIdle, 400);
        return;
      }
      if (!dialog.open) dialog.showModal();
    };
    showWhenIdle();
    return () => window.clearTimeout(timer);
  }, [offer]);
  if (!offer) return null;
  const { version } = offer;
  async function choose(choice: Choice) {
    if (busy) return;
    setBusy(true);
    setError('');
    try {
      await invoke('update_choice', { choice, version, today: localDay() });
      popup.current?.close();
      if (choice === 'install') window.scidrawCanvas.tip(tr('已在浏览器中请求下载，请按提示完成安装。'));
    } catch {
      setError(choice === 'install' ? tr('无法打开下载链接，请重试。') : tr('未能保存提醒设置，请重试。'));
    } finally {
      setBusy(false);
    }
  }
  return <dialog ref={popup} id="update-dialog" aria-labelledby="update-title"
    aria-describedby="update-detail" onCancel={event => { if (busy) event.preventDefault(); }}
    onClose={() => useUpdates.setState({ offer: undefined })}>
    <div className="spread">
      <span className="update-product">SciDraw</span>
      <button type="button" aria-label={tr('关闭')} disabled={busy} onClick={() => popup.current?.close()}>
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          <path stroke="currentColor" strokeWidth="1.5" d="m3 3 10 10M13 3 3 13" />
        </svg>
      </button>
    </div>
    <h2 id="update-title">{tr('发现新版本 {0}', version)}</h2>
    <p>{tr('当前版本 {0} · 来自 GitHub 正式发布', window.snapshot?.appPrefs?.version ?? '')}</p>
    <p id="update-detail">{isWindows
      ? tr('将用浏览器下载 Windows 便携包。保存图稿并退出后，解压到新文件夹，打开新版 SciDraw.exe。')
      : tr('将用浏览器下载 Mac 安装包。保存图稿并退出后，打开 DMG，将新版 SciDraw 拖入“应用程序”替换旧版。')}</p>
    {error && <p role="alert">{error}</p>}
    <div className="foot">
      <button type="button" data-update="skip" disabled={busy}
        onClick={() => void choose('skip')}>{tr('跳过此版本')}</button>
      <button type="button" data-update="today" className="secondary" disabled={busy}
        onClick={() => void choose('today')}>{tr('今日不再提醒')}</button>
      <button type="button" data-update="install" className="primary" disabled={busy}
        onClick={() => void choose('install')}>{tr('更新到最新版')}</button>
    </div>
  </dialog>;
}
