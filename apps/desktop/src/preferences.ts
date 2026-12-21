export const gridSteps = [0.5, 1, 2, 2.5, 5, 10, 20] as const;

export interface AppPreferences {
  theme: 'system' | 'light' | 'dark';
  startup: 'sample' | 'blank';
  automaticLanguage: boolean;
  compact: boolean;
  quickbar:boolean;
  shortcuts:Record<string,string>;
  widthMm: number;
  heightMm: number;
  exportFormat: 'pdf' | 'svg' | 'png';
  pngPpi: 300 | 600;
  textModel: string;
  visionModel: string;
  textPort: number;
  visionPort: number;
  version: string;
}

// A snapshot supplies native defaults. Keep old snapshots usable during a
// development reload and before the native peer sends its first projection.
export const initialPreferences: AppPreferences = {
  theme: 'system', startup: 'sample', automaticLanguage: false, compact: false,quickbar:true,shortcuts:{},
  widthMm: 156, heightMm: 96, exportFormat: 'pdf', pngPpi: 600,
  textModel: 'qwen3:8b', visionModel: '', textPort: 11434, visionPort: 11434,
  version: '',
};

const appearance = window.matchMedia?.('(prefers-color-scheme: dark)');
let theme: AppPreferences['theme'] = 'system';
export function applyTheme(next: AppPreferences['theme']) {
  theme = next;
  const dark = next === 'dark' || (next === 'system' && appearance?.matches);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
}
appearance?.addEventListener('change', () => applyTheme(theme));
