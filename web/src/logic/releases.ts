import { useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Release, ReleasePage, Tag } from '../api/types';
import { useI18n } from '../i18n';
import { useResource } from '../lib/useResource';
import type { HubProps } from './hosting';
import { usePages } from './pages';
import { useAction, useShell } from './shell';
import { usePushTag } from './tags';

export interface ReleaseDraft {
  tag: string;
  title: string;
  notes: string;
  prerelease: boolean;
}

export function useReleases({ project, status }: HubProps) {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const pushTag = usePushTag(project);
  const base = `/projects/${project.id}/github/releases`;
  const list = usePages(
    project.id,
    (cursor) => api.get<ReleasePage>(base, { cursor }),
    (page) => page.releases,
    (item: Release) => item.id,
  );
  const tags = useResource(`${project.id}:${status.head}`, () => api.get<Tag[]>(`/projects/${project.id}/tags`));
  const [chosen, choose] = useState<number | null>(null);
  /** The words of a new release, or of the one that is being changed. */
  const [draft, setDraft] = useState<(ReleaseDraft & { id: number | null }) | null>(null);
  const known = new Set(list.all.map((item) => item.tag));
  const free = (tags.data ?? []).filter((tag) => !known.has(tag.name));
  const release = list.all.find((item) => item.id === chosen) ?? list.all[0];

  /** A tag that GitHub does not know yet is sent there, if the user agrees. */
  const withTag = async <T>(tag: string, action: () => Promise<T>): Promise<T | null> => {
    try {
      return await action();
    } catch (reason) {
      if (toApiError(reason).code !== 'release_tag_missing') throw reason;
      const agreed = await confirm({
        title: t('release.push_tag_title', { tag }),
        lines: [t('release.push_tag_text')],
        confirm: t('release.push_tag'),
      });
      return agreed && (await pushTag(tag)) ? action() : null;
    }
  };
  const words = (item: ReleaseDraft | Release, isDraft: boolean) => ({
    title: item.title,
    notes: item.notes,
    prerelease: item.prerelease,
    draft: isDraft,
  });
  const show = async (id: number) => {
    setDraft(null);
    await list.reload();
    choose(id);
  };
  const askToPublish = (tag: string) =>
    confirm({
      title: t('release.publish_title', { tag }),
      lines: [t('release.publish_text')],
      confirm: t('release.publish'),
    });
  const send = async (publish: boolean) => {
    if (!draft || (publish && !(await askToPublish(draft.tag)))) return;
    await run(publish ? 'publish' : 'save', async () => {
      const body = words(draft, !publish);
      const saved =
        draft.id === null
          ? await withTag(draft.tag, () => api.post<Release>(base, { tag: draft.tag, ...body }))
          : await api.put<Release>(`${base}/${draft.id}`, body);
      if (!saved) return;
      await show(saved.id);
      notify({ tone: 'ok', title: t(publish ? 'release.published' : 'release.saved', { tag: draft.tag }) });
    });
  };
  return {
    list,
    release,
    choose: (id: number) => {
      choose(id);
      setDraft(null);
    },
    free,
    draft,
    change: (part: Partial<ReleaseDraft>) => draft && setDraft({ ...draft, ...part }),
    startNew: () => setDraft({ id: null, tag: free[0]?.name ?? '', title: '', notes: '', prerelease: false }),
    startChange: (item: Release) => {
      const { id, tag, title, notes, prerelease } = item;
      setDraft({ id, tag, title, notes, prerelease });
    },
    stop: () => setDraft(null),
    busy,
    suggest: () =>
      run('notes', async () => {
        if (!draft) return;
        const found = await withTag(draft.tag, () =>
          api.post<{ title: string; notes: string }>(`${base}/notes`, { tag: draft.tag }),
        );
        if (found) setDraft({ ...draft, title: draft.title || found.title, notes: found.notes });
      }),
    save: () => send(false),
    publish: () => send(true),
    publishDraft: async (item: Release) => {
      if (!(await askToPublish(item.tag))) return;
      await run('publish', async () => {
        await api.put(`${base}/${item.id}`, words(item, false));
        await show(item.id);
        notify({ tone: 'ok', title: t('release.published', { tag: item.tag }) });
      });
    },
    remove: async (item: Release) => {
      const agreed = await confirm({
        title: t('release.delete_title', { tag: item.tag }),
        lines: [t('release.delete_text')],
        confirm: t('release.delete'),
        danger: true,
      });
      if (!agreed) return;
      await run('delete', async () => {
        await api.remove(`${base}/${item.id}`);
        choose(null);
        await list.reload();
        notify({ tone: 'ok', title: t('release.deleted', { tag: item.tag }) });
      });
    },
    attach: (item: Release, files: File[]) =>
      run('attach', async () => {
        for (const file of files) await api.upload(`${base}/${item.id}/assets`, file, { name: file.name });
        await list.reload();
        notify({ tone: 'ok', title: t('release.attached', { count: files.length }) });
      }),
  };
}

export type ReleasesState = ReturnType<typeof useReleases>;
