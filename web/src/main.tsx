import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { api, signInFromAddress, toApiError } from './api/client';
import type { Settings } from './api/types';
import { INTERFACES, lastInterface, rememberInterface } from './interfaces';
import { Root } from './logic/Root';

// An expired code is no reason to stop: the window may be signed in already.
const project = await signInFromAddress().catch(() => null);
const start = await api.get<Settings>('/settings').catch(toApiError);
const id = start instanceof Error ? lastInterface() : start.interface;
rememberInterface(id);
document.documentElement.dataset.interface = id;
const { default: parts } = await INTERFACES[id]();

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Root parts={parts} start={start} startProject={project} />
  </StrictMode>,
);
