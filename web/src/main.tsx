import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { api, signInFromAddress, toApiError } from './api/client';
import type { Settings } from './api/types';
import { INTERFACES, lastInterface, rememberInterface } from './interfaces';
import { later } from './lib/later';
import { showBarsWhileScrolling } from './lib/scrolling';
import { Root } from './logic/Root';

async function start() {
  // An expired code is no reason to stop: the window may be signed in already.
  const project = await signInFromAddress().catch(() => null);
  const start = await api.get<Settings>('/settings').catch(toApiError);
  const id = start instanceof Error ? lastInterface() : start.interface;
  rememberInterface(id);
  document.documentElement.dataset.interface = id;
  showBarsWhileScrolling();
  const { default: parts } = await later(INTERFACES[id]);

  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      <Root parts={parts} start={start} startProject={project} />
    </StrictMode>,
  );
}

/** `public/recover.js` listens, and shows the reason if there is one. */
const tell = (reason: string | null) => dispatchEvent(new CustomEvent('owo-start', { detail: reason }));

start().then(
  () => tell(null),
  (error) => tell(String(error?.detail ?? error)),
);
