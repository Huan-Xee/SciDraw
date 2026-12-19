import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { Workbench } from './Workbench';
import { startDesktop } from './desktop';
import './workbench.css';

const root = createRoot(document.getElementById('workbench')!);
flushSync(() => root.render(<Workbench />));
void startDesktop();
