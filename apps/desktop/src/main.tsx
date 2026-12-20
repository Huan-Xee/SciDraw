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

const root = createRoot(document.getElementById('workbench')!);
flushSync(() => root.render(<Workbench />));
void startDesktop();
