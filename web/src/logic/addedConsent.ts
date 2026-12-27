import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { api } from '../api/client';
import type { AiPolicy, Project } from '../api/types';
import { firstPolicy, projectLabels, stillAsking } from '../lib/addedConsent';
import { oneByOne } from '../lib/oneByOne';
import { isCovered } from '../lib/windows';
import { useGuide } from './guide';
import { useShell } from './shell';
import { useTools } from './tools';

/** Batches can arrive even while the guide or the first commit is still open. */
const listeners = new Set<() => void>();
const watch = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};
let next: Project[] | null = null;
const line = oneByOne<Project[]>((batch) => {
  next = batch;
  listeners.forEach((listener) => listener());
});

export const useNextBatch = () => useSyncExternalStore(watch, () => next);

export function offerConsent(added: Project[]) {
  if (added.some((one) => one.ai_policy === 'ask') && sessionStorage.getItem('owo-skip-added-consent') === null) {
    line.add(added);
  }
}

/** A fresh look after the other windows close. Nobody has to wait for this to add a project. */
export function useAddedConsent() {
  const batch = useNextBatch();
  const { page } = useGuide();
  const { tool } = useTools();
  const { fail } = useShell();
  const [shown, show] = useState<Project[] | null>(null);
  useEffect(() => {
    if (!batch || page || tool || shown) return;
    let stopped = false;
    const ask = async () => {
      if (isCovered()) return;
      clearInterval(timer);
      try {
        const { projects } = await api.get<{ projects: Project[] }>('/projects');
        if (stopped) return;
        const wanted = stillAsking(batch, projects);
        if (!wanted.length) line.done(batch);
        else if (isCovered()) timer = setInterval(ask, 400);
        else show(wanted);
      } catch (error) {
        if (stopped) return;
        line.done(batch);
        fail(error);
      }
    };
    // Give the windows opened by the same action time to appear.
    let timer = setInterval(ask, 400);
    return () => {
      stopped = true;
      clearInterval(timer);
    };
  }, [batch, page, tool, shown, fail]);

  return shown && {
    projects: shown,
    close: () => {
      show(null);
      line.done(batch!);
    },
  };
}

/** Only write explicit choices, reading each project again just before changing it. */
export function useFirstPolicies(projects: Project[], close: () => void) {
  const { changeProject, fail } = useShell();
  const [choices, setChoices] = useState<Record<string, AiPolicy>>({});
  const [busy, setBusy] = useState<string | null>(null);
  const [saved, setSaved] = useState(new Set<string>());
  const rows = useMemo(() => projectLabels(projects).filter(({ id }) => !saved.has(id)), [projects, saved]);
  return {
    busy,
    rows,
    close: () => {
      if (!busy) close();
    },
    choice: (id: string) => choices[id] ?? 'ask',
    choose: (id: string, value: AiPolicy) => setChoices((old) => ({ ...old, [id]: value })),
    save: async (single?: AiPolicy) => {
      setBusy(single ?? 'save');
      const finished = new Set(saved);
      try {
        for (const project of projects) {
          const policy = single ?? choices[project.id];
          if (!policy || policy === 'ask' || saved.has(project.id)) continue;
          await changeProject(project, (now) => firstPolicy(now, policy));
          finished.add(project.id);
        }
        close();
      } catch (error) {
        // If part of the list was saved, retry only what is left.
        setSaved(finished);
        fail(error);
      } finally {
        setBusy(null);
      }
    },
  };
}
