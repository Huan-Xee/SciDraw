import { locale, type Language } from './i18n.ts';
import { flushSync } from 'react-dom';
import { create } from 'zustand';
import type { Icons, Panels, Snapshot } from './editor';

export interface View extends Panels {
  language: Language;
  keys: Record<string, string>;
  pages: Snapshot['pages'];
  activePage: string;
  title: string;
  revision: number;
  selection: number;
  filename: string;
  dirty: boolean;
  undo: boolean;
  redo: boolean;
  smart: boolean;
  grid: boolean;
  agent: boolean;
  valid: number;
  canWriteFiles: boolean;
  canCreateProjects: boolean;
  pending: number;
  proposals: number;
}

interface Workbench {
  view: View | null;
  zoom: number;
  icons: Icons;
  failure?: string;
}
export const useWorkbench = create<Workbench>(() => ({ view: null, zoom: 100, icons: {} }));

export function project(snapshot: Snapshot, panels: Panels, percent: number, icons: Icons) {
  const keys = snapshot.appPrefs?.shortcuts ?? {};
  const lastKeys = useWorkbench.getState().view?.keys;
  const view: View = {
    keys: lastKeys && JSON.stringify(lastKeys) === JSON.stringify(keys) ? lastKeys : keys,
    ...panels,
    language: locale(),
    pages: snapshot.pages ?? [],
    activePage: snapshot.activePage,
    title: snapshot.doc.title,
    revision: snapshot.doc.revision,
    selection: snapshot.selected.length,
    filename: snapshot.filename,
    dirty: snapshot.dirty,
    undo: snapshot.undo,
    redo: snapshot.redo,
    smart: snapshot.snapEnabled,
    grid: snapshot.gridPrefs.snap,
    agent: snapshot.enabled,
    valid: snapshot.access.filter((a) => a.valid).length,
    canWriteFiles: snapshot.access.some((a) => a.valid && (a.permissions?.save || a.permissions?.export)),
    canCreateProjects: snapshot.access.some((a) => a.valid && a.permissions?.create),
    pending: snapshot.pending.length,
    proposals: snapshot.proposals.length,
  };
  const last = useWorkbench.getState();
  const previous = last.view;
  if (
    previous &&
    !last.failure &&
    last.zoom === percent &&
    last.icons === icons &&
    (Object.keys(view) as (keyof View)[]).every((key) => view[key] === previous[key])
  )
    return;
  // The native gesture handler measures the toolbar and grid immediately
  // after a reset. Finish only this projection before returning to it.
  flushSync(() => useWorkbench.setState({ view, zoom: percent, icons, failure: undefined }));
}

export function zoom(percent: number) {
  const value = percent;
  if (value !== useWorkbench.getState().zoom) useWorkbench.setState({ zoom: value });
}

export function refreshAlignment() {
  const { view } = useWorkbench.getState();
  const state = window.snapshot;
  if (view && state) {
    useWorkbench.setState({ view: { ...view, smart: state.snapEnabled, grid: state.gridPrefs.snap } });
  }
}
