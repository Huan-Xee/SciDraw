import { invoke } from '@tauri-apps/api/core';
import { bindCanvas } from '../editor/runtime.mjs';
export interface GridPreferences {
  rulers: boolean;
  visible: boolean;
  snap: boolean;
  step: number;
}

interface ShapePreferences {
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
  gridPrefs: GridPreferences;
  shapePrefs: ShapePreferences;
  enabled: boolean;
  access: { valid: boolean }[];
  pending: string[];
  proposals: unknown[];
}

export interface Panels {
  slot: 'library' | 'layers';
  panel: 'props' | 'history';
  tool: 'pointer' | 'hand' | 'connect' | 'brush';
}

export type Icons = Readonly<Record<string, string>>;
type SnapshotEvent = 'state' | 'reset' | 'tick' | 'pair' | 'installed';
interface CheckResult {
  pageId: string;
  revision: number;
  export: boolean;
  issues: { severity: string; message: string; suggestion: string; objectId?: string }[];
}
type EventData = Record<SnapshotEvent, Snapshot> & {
  gridSetting: GridPreferences;
  snapSetting: boolean;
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
  applySnapshot(kind: SnapshotEvent, state: Snapshot): void;
  tip(message: string, error?: boolean): void;
  checks(result: CheckResult): void;
  command(name: string): void;
  setGridPrefs(prefs: GridPreferences): void;
  setSnapping(on: boolean): void;
  setShapePrefs(prefs: ShapePreferences): void;
}

interface WorkbenchHost {
  project(state: Snapshot, panels: Panels, percentage: number, icons: Icons): void;
  zoom(percentage: number): void;
}

declare global {
  const __EDITOR_SCRIPTS__: readonly string[];
  interface Window {
    scidrawCanvas: Surface;
    scidrawGraphics: ReturnType<typeof bindCanvas>;
    scidrawThumbnails: (keys: string[]) => Promise<string[]>;
    sciWorkshop: (request: Record<string, unknown>) => Promise<unknown>;
    sciModel: (args: { prompt: string; port: number; model: string }) => Promise<string>;
    scidrawUI: WorkbenchHost;
    snapshot?: Snapshot;
    receive<K extends keyof EventData>(kind: K, data: EventData[K]): void;
    post(action: string, fields?: Record<string, unknown>): void;
  }
}

export async function loadCanvas() {
  const response = await window.fetch('/editor/scidraw_canvas.wasm');
  if (!response.ok) throw new Error('无法载入本地 Rust 画布');
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer(), {});
  window.scidrawGraphics = bindCanvas(instance);
  window.scidrawThumbnails = (keys) => invoke<string[]>('stencil_thumbnails', { keys });
  for (const filename of __EDITOR_SCRIPTS__) {
    await new Promise<void>((resolve, reject) => {
      const script = document.createElement('script');
      script.src = '/editor/' + filename;
      script.onload = () => resolve();
      script.onerror = () => reject(new Error('无法加载本地绘图资源 ' + filename));
      document.head.appendChild(script);
    });
  }
  if (!window.scidrawCanvas) throw new Error('画布初始化失败，请检查本地资源。');
}
