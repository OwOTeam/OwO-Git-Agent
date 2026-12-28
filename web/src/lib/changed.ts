import { useEffect } from 'react';

const NAME = 'owo-changed';
const HOSTING = 'owo-hosting';
const HOOKS = 'owo-hooks';

interface Change {
  project: string;
  /** What the views do because of it. */
  work: unknown[];
}

/** Tells every view that something happened in a project. Resolves when all of
 * them show it. */
export async function announce(project: string): Promise<void> {
  const work: unknown[] = [];
  dispatchEvent(new CustomEvent<Change>(NAME, { detail: { project, work } }));
  await Promise.all(work);
}

/** Calls `run` when something happened in `project`, or in any project. */
export function useChanged(project: string | null, run: () => unknown) {
  useEffect(() => {
    const listen = (event: Event) => {
      const change = (event as CustomEvent<Change>).detail;
      if (project === null || change.project === project) change.work.push(run());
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

const TALKS = 'owo-talks';

/** Tells the board that another answer about conversations has been saved, and whether it was asked for in the question. */
export const announceTalks = (asked: boolean) => dispatchEvent(new CustomEvent(TALKS, { detail: asked }));

export function useTalksChanged(run: (asked: boolean) => void) {
  useEffect(() => {
    const listen = (event: Event) => run((event as CustomEvent<boolean>).detail);
    addEventListener(TALKS, listen);
    return () => removeEventListener(TALKS, listen);
  }, [run]);
}

const USAGE = 'owo-usage';

/** Tells that a model was used, so that less credit is left. */
export const announceUsage = () => dispatchEvent(new Event(USAGE));

export function useUsageChanged(run: () => void) {
  useEffect(() => {
    addEventListener(USAGE, run);
    return () => removeEventListener(USAGE, run);
  }, [run]);
}

const QUEUE = 'owo-queue';

/** Tells that the line of heavy work was changed here. */
export const announceQueue = () => dispatchEvent(new Event(QUEUE));

export function useQueueChanged(run: () => void) {
  useEffect(() => {
    addEventListener(QUEUE, run);
    return () => removeEventListener(QUEUE, run);
  }, [run]);
}

/** Tells that the hook of an agent or the consent of a project came or went. */
export const announceHooks = () => dispatchEvent(new Event(HOOKS));

export function useHooksChanged(run: () => unknown) {
  useEffect(() => {
    const listen = () => void run();
    addEventListener(HOOKS, listen);
    return () => removeEventListener(HOOKS, listen);
  }, [run]);
}

const MODELS = 'owo-models';

export const announceModels = () => dispatchEvent(new Event(MODELS));

export function useModelsChanged(reload: () => void) {
  useEffect(() => {
    addEventListener(MODELS, reload);
    addEventListener('focus', reload);
    return () => {
      removeEventListener(MODELS, reload);
      removeEventListener('focus', reload);
    };
  }, [reload]);
}
