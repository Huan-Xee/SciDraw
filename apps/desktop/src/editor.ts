import { tr } from './i18n.ts';
import type { AppPreferences } from './preferences';
import type { EditorSnapshot, SelectionDelta } from './editor/model';
import { invoke } from '@tauri-apps/api/core';
import { bindCanvas } from './editor/runtime';
export interface GridPreferences {
  rulers: boolean;
  visible: boolean;
  snap: boolean;
  step: number;
}

export interface ShapePreferences {
  favorites: string[];
  recent: string[];
}

// This is the view of the Rust snapshot needed by React. The canvas receives
// the original object, including scene data and plugin definitions.
export interface PageInfo {
  id: string;
  name: string;
  widthMm: number;
  heightMm: number;
}
export interface Snapshot {
  pages: PageInfo[];
  activePage: string;
  doc: { title: string; revision: number };
  selected: string[];
  undo: boolean;
  redo: boolean;
  dirty: boolean;
  filename: string;
  snapEnabled: boolean;
  appPrefs: AppPreferences;
  gridPrefs: GridPreferences;
  shapePrefs: ShapePreferences;
  enabled: boolean;
  access: {
    client: string;
    valid: boolean;
    mode: 'read' | 'preview' | 'apply' | 'redraw';
    ids: string[];
    until: number;
    folderName?: string;
    permissions?: {
      preview: boolean;
      create: boolean;
      save: boolean;
      export: boolean;
      saveTarget?: 'new' | 'bound' | 'changed';
    };
  }[];
  pending: string[];
  proposals: unknown[];
}

export interface Panels {
  slot: 'library' | 'layers';
  panel: 'props' | 'history';
  tool: 'pointer' | 'hand' | 'connect' | 'brush';
}

export type Icons = Readonly<Record<string, string>>;
export type SnapshotEvent = 'state' | 'reset' | 'tick' | 'pair' | 'installed' | 'selection';
export interface CheckResult {
  png?: { ppi: number; width: number; height: number; bytes: number; allowed: boolean }[];
  pageId: string;
  revision: number;
  export: boolean;
  issues: { severity: string; message: string; suggestion: string; objectId?: string }[];
}
type EventData = Record<SnapshotEvent, EditorSnapshot> & {
  selectionDelta: SelectionDelta;
  accessDelta: SelectionDelta;
  gridSetting: GridPreferences;
  appSettings: AppPreferences;
  checkUpdate: null;
  snapSetting: boolean;
  languageSetting: string;
  shapePrefs: ShapePreferences;
  command: string;
  checks: CheckResult;
  toast: string;
  error: string;
  exported: string;
};
export type EditorEvent = {
  [K in keyof EventData]: { kind: K; data: EventData[K] };
}[keyof EventData];

interface Surface {
  applySnapshot(kind: SnapshotEvent, state: EditorSnapshot): void;
  tip(message: string, error?: boolean): void;
  checks(result: CheckResult): void;
  command(name: string): void;
  setGridPrefs(prefs: GridPreferences): void;
  setSnapping(on: boolean): void;
  setAppPrefs(prefs: AppPreferences): void;
  refreshLanguage(): void;
  setShapePrefs(prefs: ShapePreferences): void;
}

interface WorkbenchHost {
  project(state: Snapshot, panels: Panels, percentage: number, icons: Icons): void;
  zoom(percentage: number): void;
}

declare global {
  interface Window {
    scidrawInitialLanguage?: string;
    scidrawInitialTheme?: AppPreferences['theme'];
    scidrawCanvas: Surface;
    scidrawGraphics: ReturnType<typeof bindCanvas>;
    scidrawThumbnails: (keys: string[]) => Promise<string[]>;
    sciMedia: (request: Record<string, unknown>) => Promise<unknown>;
    sciWorkshop: (request: Record<string, unknown>) => Promise<unknown>;
    sciModel: (args: { prompt: string; port: number; model: string }) => Promise<string>;
    scidrawUI: WorkbenchHost;
    snapshot?: EditorSnapshot;
    receive<K extends keyof EventData>(kind: K, data: EventData[K]): void;
    post(action: string, fields?: Record<string, unknown>): void;
  }
}

export async function loadCanvas() {
  const response = await window.fetch('/editor/scidraw_canvas.wasm');
  if (!response.ok) throw new Error(tr('无法载入本地 Rust 画布'));
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer(), {});
  window.scidrawGraphics = bindCanvas(instance);
  window.scidrawThumbnails = (keys) => invoke<string[]>('stencil_thumbnails', { keys });
  // Editor modules bind listeners to the mounted DOM and use the initialized WASM kernel.
  const { surface } = await import('./editor/interaction');
  window.scidrawCanvas = surface;
}
