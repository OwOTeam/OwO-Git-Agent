import { useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Release, ReleasePage, Tag } from '../api/types';
import { useI18n } from '../i18n';
import { useKept } from '../lib/kept';
import { useResource } from '../lib/useResource';
import { useDiscard } from './agree';
import type { HubProps } from './hosting';
import { usePages } from './pages';
import { useAction, useShell } from './shell';
import { syncAvailability } from './syncAvailability';
import { usePushTags } from './tags';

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
  const pushTags = usePushTags(project, status);
  const { push: tagPushReason } = syncAvailability(t, status, 'tags');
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
  const [draft, setDraft] = useKept<(ReleaseDraft & { id: number | null }) | null>(`release:${project.id}`, null);
  const discard = useDiscard();
  const known = new Set(list.all.map((item) => item.tag));
  const free = (tags.data ?? []).filter((tag) => !known.has(tag.name));
  const release = list.all.find((item) => item.id === chosen) ?? list.all[0];

  /** A tag that GitHub does not know yet is sent there, if the user agrees. */
  const withTag = async <T>(tag: string, action: () => Promise<T>): Promise<T | null> => {
    try {
      return await action();
    } catch (reason) {
      if (toApiError(reason).code !== 'release_tag_missing') throw reason;
      const about = {
        title: t('release.push_tag_title', { tag }),
        lines: [t('release.push_tag_text')],
        confirm: t('release.push_tag'),
      };
      return (await pushTags([tag], about)) ? action() : null;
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
    if (!draft || (draft.id === null && tagPushReason) || (publish && !(await askToPublish(draft.tag)))) return;
    await run({ name: publish ? 'publish' : 'save', project, operation: t(publish ? 'release.publish' : 'release.save_draft') }, async () => {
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
  /** Leaves the form. Asks first if something was typed. */
  const leave = async () => {
    const before = list.all.find((item) => item.id === draft?.id);
    const typed = draft && (draft.title !== (before?.title ?? '') || draft.notes !== (before?.notes ?? ''));
    if (typed && !(await discard())) return false;
    setDraft(null);
    return true;
  };
  return {
    list,
    release,
    choose: async (id: number) => {
      if (await leave()) choose(id);
    },
    free,
    tagPushReason,
    draft,
    change: (part: Partial<ReleaseDraft>) => draft && setDraft({ ...draft, ...part }),
    startNew: () => setDraft({ id: null, tag: free[0]?.name ?? '', title: '', notes: '', prerelease: false }),
    startChange: (item: Release) => {
      const { id, tag, title, notes, prerelease } = item;
      setDraft({ id, tag, title, notes, prerelease });
    },
    stop: () => void leave(),
    busy,
    suggest: () =>
      run({ name: 'notes', project, operation: t('release.notes') }, async () => {
        if (!draft || tagPushReason) return;
        const found = await withTag(draft.tag, () =>
          api.post<{ title: string; notes: string }>(`${base}/notes`, { tag: draft.tag }),
        );
        if (!found) return;
        // What was typed stays, also what was typed while waiting.
        setDraft((now) => {
          if (!now || now.notes.includes(found.notes)) return now;
          const notes = now.notes.trim() ? `${now.notes.trimEnd()}\n\n${found.notes}` : found.notes;
          return { ...now, title: now.title || found.title, notes };
        });
      }),
    save: () => send(false),
    publish: () => send(true),
    publishDraft: async (item: Release) => {
      if (!(await askToPublish(item.tag))) return;
      await run({ name: 'publish', project, operation: t('release.publish') }, async () => {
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
      await run({ name: 'delete', project, operation: t('release.delete') }, async () => {
        await api.remove(`${base}/${item.id}`);
        choose(null);
        await list.reload();
        notify({ tone: 'ok', title: t('release.deleted', { tag: item.tag }) });
      });
    },
    attach: (item: Release, files: File[]) =>
      run({ name: 'attach', project, operation: t('release.attach') }, async () => {
        for (const file of files) await api.upload(`${base}/${item.id}/assets`, file, { name: file.name });
        await list.reload();
        notify({ tone: 'ok', title: t('release.attached', { count: files.length }) });
      }),
  };
}

export type ReleasesState = ReturnType<typeof useReleases>;
