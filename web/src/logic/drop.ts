import { useEffect, useState } from 'react';
import { api } from '../api/client';
import type { Candidate, Dropped, Place, Project } from '../api/types';
import { useI18n } from '../i18n';
import { bringsFiles, describeEntry, entriesOf } from '../lib/dropped';
import { someOf } from './agree';
import { useAction, useShell } from './shell';

interface Options {
  projects: Project[];
  /** Shows a project, new or not. */
  onShow: (id: string) => void;
  onAdded: () => Promise<void>;
  /** Opens the dialog in which a folder can be entered. */
  onEnter: () => void;
}

/** Folders and files that are dropped anywhere on the window become projects. */
export function useDrop({ projects, onShow, onAdded, onEnter }: Options) {
  const { t } = useI18n();
  const { ask, confirm, notify } = useShell();
  const { busy, run } = useAction();
  const [over, setOver] = useState(false);

  /** Which repositories were meant. Empty if there are none, or nobody knows. */
  const repositoriesOf = async (dropped: Dropped): Promise<string[]> => {
    const { name } = dropped;
    const places = await api.post<Place[]>('/discover/dropped', dropped);
    if (!places.length) {
      const action = { label: t('drop.enter'), run: onEnter };
      notify({ tone: 'attention', title: t('drop.lost', { name }), detail: t('drop.lost_text'), action });
      return [];
    }
    const found = [...new Set(places.flatMap((place) => place.repository ?? []))];
    if (found.length === 1) return found;
    if (found.length > 1) {
      const answer = await ask({
        title: t('drop.which', { name }),
        lines: [t('drop.which_text')],
        options: found.map((path) => ({ id: path, label: path })),
        confirm: t('drop.add'),
        easy: true,
      });
      return answer ? [answer.option] : [];
    }
    // A folder that is no repository may be the one that holds all projects.
    const inside = dropped.folder ? await api.post<Candidate[]>('/discover/folder', { folder: places[0]!.path }) : [];
    const fresh = inside.filter((item) => !item.added).map((item) => item.path);
    if (!inside.length) {
      notify({ tone: 'attention', title: t('drop.no_git', { name }), detail: t('drop.no_git_text') });
      return [];
    }
    if (!fresh.length) return [inside[0]!.path];
    const agreed = await confirm({
      title: t('drop.inside', { name, count: fresh.length }),
      lines: [],
      items: someOf(fresh),
      confirm: t('drop.add'),
      easy: true,
    });
    return agreed ? fresh : [];
  };
  const take = (entries: FileSystemEntry[]) =>
    run('drop', async () => {
      const paths: string[] = [];
      // One after the other: each may ask something.
      for (const entry of entries) paths.push(...(await repositoriesOf(await describeEntry(entry))));
      const fresh = [...new Set(paths)].filter((path) => !projects.some((project) => project.path === path));
      const results = fresh.length ? await api.post<{ repo: Project | null }[]>('/projects', { paths: fresh }) : [];
      const added = results.flatMap((result) => result.repo ?? []);
      if (added.length) {
        await onAdded();
        const names = added.map((project) => project.name).join(', ');
        notify({ tone: 'ok', title: t('drop.added', { count: added.length, names }) });
      }
      const shown = added[0] ?? projects.find((project) => paths.includes(project.path));
      if (!shown) return;
      if (!added.length) notify({ tone: 'info', title: t('drop.known', { name: shown.name }) });
      onShow(shown.id);
    });

  useEffect(() => {
    // The page must never open a file that missed a target.
    const enter = (event: DragEvent) => {
      if (!bringsFiles(event)) return;
      event.preventDefault();
      event.stopPropagation();
      event.dataTransfer!.dropEffect = 'copy';
      setOver(true);
    };
    const leave = (event: DragEvent) => {
      if (!event.relatedTarget) setOver(false);
    };
    const drop = (event: DragEvent) => {
      setOver(false);
      if (!bringsFiles(event)) return;
      event.preventDefault();
      event.stopPropagation();
      void take(entriesOf(event));
    };
    const options = { capture: true };
    addEventListener('dragenter', enter, options);
    addEventListener('dragover', enter, options);
    addEventListener('dragleave', leave, options);
    addEventListener('drop', drop, options);
    return () => {
      removeEventListener('dragenter', enter, options);
      removeEventListener('dragover', enter, options);
      removeEventListener('dragleave', leave, options);
      removeEventListener('drop', drop, options);
    };
  });
  return { over, busy: busy !== null };
}
