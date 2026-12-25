import { useEffect, useState } from 'react';
import { api } from '../api/client';
import type { Candidate, Dropped, Place } from '../api/types';
import { useI18n } from '../i18n';
import { bringsFiles, describeEntry, entriesOf } from '../lib/dropped';
import { useAdding } from './adding';
import { someOf } from './agree';
import { useAction, useShell } from './shell';

interface Options {
  /** Shows a project, new or not. */
  onShow: (id: string) => void;
  onAdded: () => Promise<void>;
  /** Opens the dialog in which a folder can be entered. */
  onEnter: () => void;
  /** Offers to make a repository of a folder. */
  onTakeOver: (folder: string) => void;
}

/** Folders and files that are dropped anywhere on the window become projects. */
export function useDrop({ onShow, onAdded, onEnter, onTakeOver }: Options) {
  const { t } = useI18n();
  const { ask, confirm, notify } = useShell();
  const { busy, run } = useAction();
  const add = useAdding((project) => onShow(project.id));
  const [over, setOver] = useState(false);

  /** Several places look the same, and only the user knows which one it is. */
  const askWhich = async (name: string, paths: string[], confirm: string): Promise<string | undefined> => {
    const answer = await ask({
      title: t('drop.which', { name }),
      lines: [t('drop.which_text')],
      options: paths.map((path) => ({ id: path, label: path })),
      confirm,
      easy: true,
    });
    return answer?.option;
  };
  /**
   * Which repositories were meant. Empty if there are none, or nobody knows.
   * Folders without Git go to `bare`.
   */
  const repositoriesOf = async (dropped: Dropped, bare: string[]): Promise<string[]> => {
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
      const answer = await askWhich(name, found, t('drop.add'));
      return answer ? [answer] : [];
    }
    // A folder that is no repository may be the one that holds all projects.
    const inside = dropped.folder ? await api.post<Candidate[]>('/discover/folder', { folder: places[0]!.path }) : [];
    const fresh = inside.filter((item) => !item.added).map((item) => item.path);
    if (!inside.length && dropped.folder) {
      const paths = places.map((place) => place.path);
      const folder = paths.length > 1 ? await askWhich(name, paths, t('common.next')) : paths[0];
      if (folder) bare.push(folder);
      return [];
    }
    if (!inside.length) {
      const folder = places[0]!.path.replace(/[\\/][^\\/]*$/, '');
      const action = { label: t('takeover.open'), run: () => onTakeOver(folder) };
      notify({ tone: 'attention', title: t('drop.no_git', { name }), detail: t('drop.no_git_text'), action });
      return [];
    }
    // Also those that are there already, so that nobody misses them in the answer.
    const all = inside.map((item) => item.path);
    if (!fresh.length) return all;
    const agreed = await confirm({
      title: t('drop.inside', { name, count: fresh.length }),
      lines: [],
      items: someOf(fresh),
      confirm: t('drop.add'),
      easy: true,
    });
    return agreed ? all : [];
  };
  const take = (entries: FileSystemEntry[]) =>
    run('drop', async () => {
      const paths: string[] = [];
      const bare: string[] = [];
      // One after the other: each may ask something.
      for (const entry of entries) paths.push(...(await repositoriesOf(await describeEntry(entry), bare)));
      const added = paths.length ? await add([...new Set(paths)]) : [];
      if (added[0]) {
        await onAdded();
        onShow(added[0].id);
      }
      const [first, ...others] = bare;
      if (!first) return;
      onTakeOver(first);
      if (others.length) notify({ tone: 'attention', title: t('takeover.one_by_one'), detail: others.join('\n') });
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
