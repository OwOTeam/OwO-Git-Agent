import { useEffect, useEffectEvent, useMemo, useRef, useState } from 'react';
import { ApiError } from '../api/client';
import type { Project, Readme, Repository } from '../api/types';
import { useI18n } from '../i18n';
import { preferredReadme } from '../lib/readme';
import { readHostedReadme } from './hosting';
import { useShell } from './shell';
import { useFamily } from './trees';

interface Choice {
  scope: string;
  path: string;
  anchor?: string;
}

interface Shown {
  scope: string;
  translation: Readme | null;
  anchor?: string;
}

export function useReadme(project: Project, repository: Repository, first: Readme | null) {
  const { language } = useI18n();
  const { fail } = useShell();
  const storage = `owo-readme-${useFamily().home(project).id}`;
  const scope = JSON.stringify([project.id, repository.url, repository.default_branch, first?.path]);
  const editions = useMemo(() => first ? [{ path: first.path, language: first.language }, ...first.others] : [], [first]);
  const [asked, ask] = useState<Choice | null>(null);
  const [shown, show] = useState<Shown | null>(null);
  const running = useRef<AbortController | null>(null);
  const chosen = asked?.scope === scope && editions.some(({ path }) => path === asked.path) ? asked : null;
  const remembered = sessionStorage.getItem(storage);
  const preferred = useMemo(() => preferredReadme(editions, remembered, language), [editions, remembered, language]);
  const wanted = chosen?.path ?? preferred;
  const translation = shown?.scope === scope && editions.some(({ path }) => path === shown.translation?.path)
    ? shown.translation
    : null;
  const visible = translation ?? first;
  const starting = Boolean(first && shown?.scope !== scope && wanted !== first.path);

  const load = useEffectEvent(async (path: string, choice: Choice | null, signal: AbortSignal) => {
    try {
      let readme: Readme | null = null;
      if (path !== first?.path) readme = path === translation?.path ? translation : await readHostedReadme(project, path, signal);
      if (signal.aborted) return;
      if (!readme && path !== first?.path) throw new ApiError('github_not_found');
      if (choice) sessionStorage.setItem(storage, path);
      show({ scope, translation: readme, anchor: choice?.anchor });
    } catch (reason) {
      if (signal.aborted) return;
      show((old) => old?.scope === scope ? old : { scope, translation: null });
      fail(reason);
    }
  });

  useEffect(() => {
    if (!wanted) return;
    const request = new AbortController();
    running.current = request;
    void load(wanted, chosen, request.signal);
    return () => request.abort();
  }, [scope, wanted, chosen]);

  return {
    editions,
    visible,
    starting,
    path: starting ? wanted : visible?.path ?? '',
    jump: shown?.scope === scope && shown.anchor !== undefined ? shown : null,
    select: (path: string, anchor?: string) => {
      if (!editions.some((edition) => edition.path === path)) return;
      running.current?.abort();
      ask({ scope, path, anchor });
    },
  };
}
