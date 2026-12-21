import { isLanguage, setLanguage } from './i18n.ts';
import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { Workbench } from './Workbench';
import { startDesktop } from './desktop';
import './editor/styles/app.css';
import './editor/styles/arrange.css';
import './editor/styles/equations.css';
import './editor/styles/packstudio.css';
import './editor/styles/studio.css';
import './workbench.css';
import './editor/styles/design.css';
import './settings.css';
import { applyTheme } from './preferences';

const root = createRoot(document.getElementById('workbench')!);
async function start() {
  applyTheme(window.scidrawInitialTheme ?? 'system');
  const initial = window.scidrawInitialLanguage ?? 'zh-CN';
  await setLanguage(isLanguage(initial) ? initial : 'en').catch(() => setLanguage('zh-CN'));
  flushSync(() => root.render(<Workbench />));
  await startDesktop();
}
void start();
