import { isLanguage, setLanguage, tr, message } from './i18n.ts';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { loadCanvas, type EditorEvent } from './editor';
import { project, refreshAlignment, useWorkbench, zoom } from './store';
import { checkUpdates } from './Updates';

const describe = (reason: unknown) => (reason instanceof Error ? reason.message : String(reason));

function receive(event: EditorEvent) {
  const surface = window.scidrawCanvas;
  switch (event.kind) {
    case 'checkUpdate':
      void checkUpdates(false);
      break;
    case 'selectionDelta':
    case 'accessDelta': {
      const old = window.snapshot;
      const { documentId, revision, statuses, ...change } = event.data;
      // A queued remote transaction or window reload can overtake a delta.
      // Never combine two revisions. Ask the single writer for a full projection.
      if (
        !old ||
        old.activePage !== change.activePage ||
        old.doc.documentId !== documentId ||
        old.doc.revision !== revision ||
        old.selectionVersion > change.selectionVersion
      ) {
        window.post('syncState');
        return;
      }
      const proposals = [];
      for (const record of statuses) {
        const item = old.proposals.find(
          (plan) =>
            plan.client === record.client &&
            plan.requestId === record.requestId &&
            plan.revision === record.revision,
        );
        if (!item || (record.valid && !item.valid)) {
          window.post('syncState');
          return;
        }
        proposals.push({ ...item, valid: record.valid, preview: record.valid ? item.preview : undefined });
      }
      surface.applySnapshot(event.kind === 'selectionDelta' ? 'selection' : 'tick', {
        ...old,
        ...change,
        proposals,
      });
      break;
    }
    case 'selection':
    case 'state':
    case 'reset':
    case 'installed':
    case 'pair':
    case 'tick':
      surface.applySnapshot(window.snapshot ? event.kind : 'reset', event.data);
      break;
    case 'appSettings':
      if (window.snapshot) surface.setAppPrefs(event.data);
      break;
    case 'gridSetting':
      if (window.snapshot) surface.setGridPrefs(event.data);
      refreshAlignment();
      break;
    case 'snapSetting':
      if (window.snapshot) surface.setSnapping(event.data);
      refreshAlignment();
      break;
    case 'languageSetting': {
      const code = event.data;
      if (isLanguage(code)) {
        window.scidrawInitialLanguage = code;
        void setLanguage(code)
          .then((applied) => {
            if (applied && window.snapshot) surface.refreshLanguage();
          })
          .catch((reason: unknown) => surface.tip(describe(reason), true));
      }
      break;
    }
    case 'shapePrefs':
      if (window.snapshot) surface.setShapePrefs(event.data);
      break;
    case 'command':
      if (window.snapshot) surface.command(event.data);
      break;
    case 'checks':
      surface.checks(event.data);
      break;
    case 'exported':
      document.querySelector<HTMLDialogElement>('#dialog')?.close();
      surface.tip(tr('已导出 {0}', event.data));
      break;
    case 'toast':
      surface.tip(event.data);
      break;
    case 'error':
      if (useWorkbench.getState().view) surface.tip(event.data, true);
      else useWorkbench.setState({ failure: message(event.data) });
      break;
  }
}

export async function startDesktop() {
  // Commands such as select → busy → edit → busy(null) must reach the same
  // Rust document in order. Failed invokes must not poison the next operation.
  let queue = Promise.resolve();
  window.post = (action, fields = {}) => {
    const message = { action, ...fields };
    queue = queue
      .then(() => invoke<void>('dispatch', { message }))
      .catch((reason: unknown) => window.receive('error', describe(reason)));
  };
  window.sciMedia = (request) => queue.then(() => invoke('media', { request }));
  window.sciWorkshop = (request) =>
    queue.then(async () => {
      const result = await invoke('workshop', { request });
      // Windows keeps selection on the UI thread and extracts PDF text on a
      // bounded worker. The native Mac command already returns the text.
      if (request.kind === 'paper' && result && typeof result === 'object' && 'ticket' in result) {
        return invoke('media', { request: { ...request, ticket: result.ticket } });
      }
      return result;
    });
  window.sciModel = (args) => invoke<string>('draw_model', args);
  window.receive = (kind, data) => {
    try {
      receive({ kind, data } as EditorEvent);
    } catch (reason) {
      const message = describe(reason);
      if (!useWorkbench.getState().view) useWorkbench.setState({ failure: message });
      else window.scidrawCanvas.tip(message, true);
    }
  };
  window.scidrawUI = { project, zoom };
  try {
    await loadCanvas();
    const unlisten = await listen<EditorEvent>('scidraw:event', ({ payload }) => {
      window.receive(payload.kind, payload.data);
    });
    window.addEventListener('pagehide', () => unlisten(), { once: true });
    window.post('ready');
  } catch (reason) {
    useWorkbench.setState({ failure: describe(reason) });
  }
}
