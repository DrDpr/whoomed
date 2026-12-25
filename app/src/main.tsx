import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import '@fontsource-variable/instrument-sans';
import './style.css';
import { Panel } from './Panel';
import { Window } from './Window';

const panel = location.pathname.endsWith('panel.html');
document.documentElement.classList.toggle('isPanel', panel);
createRoot(document.getElementById('root')!).render(<StrictMode>{panel ? <Panel /> : <Window />}</StrictMode>);
