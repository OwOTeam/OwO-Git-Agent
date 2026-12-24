import { useEffect } from 'react';

const NAME = 'owo-changed';
const HOSTING = 'owo-hosting';

/** Tells every view that something happened in a project. */
export const announce = (project: string) => dispatchEvent(new CustomEvent(NAME, { detail: project }));

/** Calls `run` when something happened in `project`, or in any project. */
export function useChanged(project: string | null, run: () => void) {
  useEffect(() => {
    const listen = (event: Event) => {
      if (project === null || (event as CustomEvent<string>).detail === project) run();
    };
    addEventListener(NAME, listen);
    return () => removeEventListener(NAME, listen);
  }, [project, run]);
}

/** Tells that an account or a repository on GitHub came or went. */
export const announceHosting = () => dispatchEvent(new Event(HOSTING));

export function useHostingChanged(run: () => void) {
  useEffect(() => {
    addEventListener(HOSTING, run);
    return () => removeEventListener(HOSTING, run);
  }, [run]);
}
