import { useMemo, useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Project, Status, Tag, TagObject } from '../api/types';
import { useI18n } from '../i18n';
import { useChanged } from '../lib/changed';
import { useResource } from '../lib/useResource';
import { useSignatures } from './signatures';
import { useProjectSigning } from './signing';
import { useRehearsed } from './rehearsed';
import { useSecretCheck } from './secrets';
import { useAction, useShell, type Question } from './shell';

/** Where a tag is: `other` means the remote has a different one of this name. */
export type TagPlace = 'here' | 'published' | 'other' | 'unknown';

/** Sends a tag to the remote. An unsigned one only if the user agrees. */
export function usePushTag(project: Project) {
  const { t } = useI18n();
  const { confirm } = useShell();
  const signing = useProjectSigning(project);
  const check = useSecretCheck();
  const rehearse = useRehearsed(project);
  return async (name: string, about?: Partial<Question>): Promise<boolean> => {
    const accepted = await check(project, { before: 'push_tags', names: [name] });
    if (!accepted) return false;
    const act = async (headers: Record<string, string>): Promise<boolean> => {
      const send = (allow: boolean) =>
        api.post(`/projects/${project.id}/tags/push`, { names: [name], allow_unsigned: allow, accepted }, headers);
      try {
        await send(false);
        return true;
      } catch (reason) {
        if (toApiError(reason).code !== 'tag_unsigned') throw reason;
      }
      const agreed = await confirm({
        title: t('tag.push_unsigned_title', { tag: name }),
        lines: [t('tag.unsigned_text'), t(signing.data?.ready ? 'tag.push_sign_first' : 'tag.unsigned_set_up')],
        confirm: t('tag.push_anyway'),
        danger: true,
      });
      if (agreed) await send(true);
      return agreed;
    };
    const done = await rehearse({
      plan: { does: 'push_tags', names: [name] },
      question: {
        title: t('tag.push_title', { tag: name }),
        lines: [t('tag.push_text')],
        confirm: t('tag.push'),
        ...about,
      },
      nothing: t('tag.push_nothing', { tag: name }),
      act,
    });
    return done?.result ?? false;
  };
}

/** Tags of a project. No tag is made or sent without a signature by accident. */
export function useTags(project: Project, status: Status, refresh: () => Promise<void>) {
  const { t } = useI18n();
  const { confirm, notify, fail } = useShell();
  const rehearse = useRehearsed(project);
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/tags`;
  const tags = useResource(`${project.id}:${status.head}`, () => api.get<Tag[]>(base));
  useChanged(project.id, tags.reload);
  // Slow and not always possible, so the list does not wait for it.
  const remote = useResource(project.id, () => api.get<TagObject[]>(`${base}/remote`));
  const signing = useProjectSigning(project);
  const all = tags.data ?? [];
  const signatures = useSignatures(
    project,
    all.map((tag) => tag.id),
  );
  const remoteIds = useMemo(() => new Map((remote.data ?? []).map((tag) => [tag.name, tag.id])), [remote.data]);

  const [name, setName] = useState('');
  const [message, setMessage] = useState('');
  const ready = signing.data?.ready ?? false;
  const [wish, setSign] = useState<boolean | null>(null);
  const [always, setAlways] = useState(true);
  const sign = ready && (wish ?? true);
  /** Signing works but is not the default: the reason tags get forgotten. */
  const canBecomeDefault = ready && signing.data?.sign_tags === false;

  const place = (tag: Tag): TagPlace => {
    if (!remote.data) return 'unknown';
    const known = remoteIds.get(tag.name);
    return known === undefined ? 'here' : known === tag.id ? 'published' : 'other';
  };
  const create = () =>
    run('create', async () => {
      const label = name.trim();
      const done = await rehearse({
        plan: { does: 'tag', name: label, target: null, message },
        question: sign
          ? {
              title: t('tag.create_title', { tag: label }),
              lines: [t('tag.target'), t('tag.signed_with', { key: signing.data?.key ?? '' })],
              confirm: t('tag.create_signed'),
              easy: true,
            }
          : {
              title: t('tag.unsigned_title', { tag: label }),
              lines: [t('tag.unsigned_text'), t(ready ? 'tag.unsigned_turn_on' : 'tag.unsigned_set_up')],
              confirm: t('tag.create_unsigned'),
            },
        act: (headers) => api.post(base, { name: label, message, sign }, headers),
      });
      if (!done) return;
      setName('');
      setMessage('');
      setSign(null);
      if (sign && canBecomeDefault && always && signing.data?.key) {
        const { key, sign_commits } = signing.data;
        await api.put('/signing', { scope: 'all', key, sign_commits, sign_tags: true });
        await signing.reload();
      }
      await refresh();
      notify({ tone: 'ok', title: t(sign ? 'tag.created_signed' : 'tag.created', { tag: label }) });
    });
  const send = usePushTag(project);
  const push = (tag: Tag) =>
    run(`push:${tag.name}`, async () => {
      if (!(await send(tag.name))) return;
      await remote.reload();
      notify({ tone: 'ok', title: t('tag.pushed', { tag: tag.name }) });
    });
  return {
    tags,
    all,
    signatures,
    signing: signing.data,
    place,
    canPush: !(remote.error?.code === 'git_no_remote'),
    /** A published tag must stay as it is: others may have it already. */
    canSign: (tag: Tag) => ready && tag.signature === null && place(tag) !== 'published' && place(tag) !== 'other',
    name,
    setName,
    message,
    setMessage,
    sign,
    setSign,
    always,
    setAlways,
    canBecomeDefault,
    ready,
    create,
    push,
    signTag: (tag: Tag) =>
      run(`sign:${tag.name}`, async () => {
        const done = await rehearse({
          plan: { does: 'sign_tag', name: tag.name },
          question: {
            title: t('tag.sign_title', { tag: tag.name }),
            lines: [t('tag.sign_text'), t('tag.signed_with', { key: signing.data?.key ?? '' })],
            confirm: t('tag.sign_now'),
            easy: true,
          },
          act: (headers) => api.post(`${base}/sign`, { name: tag.name }, headers),
        });
        if (!done) return;
        await refresh();
        notify({ tone: 'ok', title: t('tag.signed', { tag: tag.name }) });
      }),
    remove: async (tag: Tag) => {
      const agreed = await confirm({
        title: t('tag.delete_title', { tag: tag.name }),
        lines: [t('tag.delete_text')],
        confirm: t('tag.delete'),
        danger: true,
      });
      if (!agreed) return;
      await run(`delete:${tag.name}`, async () => {
        const deleted = await api.post<TagObject>(`${base}/delete`, { name: tag.name });
        await refresh();
        notify({
          tone: 'ok',
          title: t('tag.deleted', { tag: tag.name }),
          action: {
            label: t('common.undo'),
            run: () => void api.post(`${base}/restore`, deleted).then(refresh).catch(fail),
          },
        });
      });
    },
    busy,
  };
}

export type Tags = ReturnType<typeof useTags>;
