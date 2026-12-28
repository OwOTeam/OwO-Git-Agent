import { useCallback, useMemo, useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Project, Remote, ServerTags, Status, Tag, TagObject } from '../api/types';
import { useI18n } from '../i18n';
import { useChanged } from '../lib/changed';
import { compareTags, countTags, type TagRow, type TagState } from '../lib/tagSync';
import { sameContent, useResource } from '../lib/useResource';
import { useSignatures } from './signatures';
import { useProjectSigning } from './signing';
import { useRehearsed } from './rehearsed';
import { useSecretCheck } from './secrets';
import { useAction, useShell, type Question } from './shell';
import { syncAvailability } from './syncAvailability';
import { useWatched, type Carried } from './transfers';
import { useTransferWords } from './transferWords';
import { useFamily } from './trees';

/** Which remote the tags of a project are compared with, if somebody chose one. */
const REMOTE = 'owo-tags-remote:';

/** Sends tags to a remote, or to the main one. Unsigned ones only if the user agrees. */
export function usePushTags(project: Project, status: Status, remote?: string) {
  const { t } = useI18n();
  const { confirm } = useShell();
  const signing = useProjectSigning(project);
  const check = useSecretCheck();
  const rehearse = useRehearsed(project);
  const watched = useWatched();
  const one = useOneOrMany();
  const { push: pushReason } = syncAvailability(t, status, 'tags');
  return async (names: string[], about?: Partial<Question>): Promise<Carried | false> => {
    if (pushReason) return false;
    const accepted = await check(project, { before: 'push_tags', names, remote });
    if (!accepted) return false;
    const act = async (headers: Record<string, string>): Promise<boolean> => {
      const send = (allow: boolean) =>
        api.post(`/projects/${project.id}/tags/push`, { names, remote, allow_unsigned: allow, accepted }, headers);
      let unsigned: string[];
      try {
        await send(false);
        return true;
      } catch (reason) {
        const { code, detail } = toApiError(reason);
        if (code !== 'tag_unsigned') throw reason;
        unsigned = detail.split('\n');
      }
      const agreed = await confirm({
        title: one(unsigned, 'tag.push_unsigned_title', 'tag.push_unsigned_many'),
        lines: [t('tag.unsigned_text'), t(signing.data?.ready ? 'tag.push_sign_first' : 'tag.unsigned_set_up')],
        items: listed(unsigned),
        confirm: t('tag.push_anyway'),
        danger: true,
      });
      if (agreed) await send(true);
      return agreed;
    };
    const { result: done, last } = await watched(project, 'tag', () => rehearse({
      plan: { does: 'push_tags', names, remote },
      question: {
        title: one(names, 'tag.push_title', 'tag.push_many'),
        lines: [t('tag.push_text')],
        items: listed(names),
        confirm: t('tag.push'),
        ...about,
      },
      nothing: one(names, 'tag.push_nothing', 'tag.push_nothing_many'),
      act,
    }));
    return done?.result ? { last } : false;
  };
}

/** A single tag is called by its name, several are counted. */
function useOneOrMany() {
  const { t } = useI18n();
  return (names: string[], one: string, many: string) =>
    names.length === 1 ? t(one, { tag: names[0]! }) : t(many, { count: names.length });
}

/** One name is in the title already. */
const listed = (names: string[]) => (names.length > 1 ? names : undefined);

/** Tags of a project. No tag is made or sent without a signature by accident. */
export function useTags(project: Project, status: Status, refresh: () => Promise<void>) {
  const { t } = useI18n();
  const { confirm, notify, fail } = useShell();
  const rehearse = useRehearsed(project);
  const one = useOneOrMany();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/tags`;
  const tags = useResource(`${project.id}:${status.head}`, () => api.get<Tag[]>(base));
  useChanged(project.id, tags.reload);
  // Not only this program adds remotes and changes addresses. Another one is another question to the server.
  const remotes = useResource(`remotes:${project.id}`, () => api.get<Remote[]>(`/projects/${project.id}/remotes`), 15_000, sameContent);
  useChanged(project.id, remotes.reload);
  // The same for all folders of the project.
  const choice = REMOTE + useFamily().home(project).id;
  const [kept, keep] = useState(() => localStorage.getItem(choice));
  const wanted = remotes.data?.some((one) => one.name === kept) ? kept! : undefined;
  // Slow and not always possible, so the list does not wait for it.
  const server = useResource(remotes.data ? JSON.stringify([project.id, wanted, remotes.data]) : null, () =>
    api.get<ServerTags>(`${base}/remote`, { remote: wanted }),
  );
  const signing = useProjectSigning(project);
  const all = useMemo(() => tags.data ?? [], [tags.data]);
  const signatures = useSignatures(
    project,
    all.map((tag) => tag.id),
  );
  const rows = useMemo(() => (tags.data ? compareTags(tags.data, server.data) : []), [tags.data, server.data]);
  const counts = useMemo(() => countTags(rows), [rows]);
  /** Only those in this state are wanted. */
  const [state, show] = useState<TagState | null>(null);
  const only = state && counts[state] > 0 ? state : null;

  const [name, setName] = useState('');
  const [message, setMessage] = useState('');
  const ready = signing.data?.ready ?? false;
  const [wish, setSign] = useState<boolean | null>(null);
  const [always, setAlways] = useState(true);
  const sign = ready && (wish ?? true);
  /** Signing works but is not the default: the reason tags get forgotten. */
  const canBecomeDefault = ready && signing.data?.sign_tags === false;

  /** What was published stays as it is: others may have it already. */
  const isPublished = ({ state }: TagRow) => state === 'same' || state === 'different';
  const create = () =>
    run({ name: 'create', project, operation: t('tag.create') }, async () => {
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
  const remote = server.data?.remote ?? undefined;
  const send = usePushTags(project, status, remote);
  const reasons = syncAvailability(t, status, 'tags');
  const chooseRemote = server.data?.remote === null ? t('sync.choose_remote') : undefined;
  const fetchReason = reasons.fetch ?? chooseRemote;
  const pushReason = reasons.push ?? chooseRemote;
  const transferWords = useTransferWords();
  const push = async (names: string[]) => {
    if (pushReason) return false;
    const done = await send(names);
    if (!done) return false;
    await server.reload();
    const arrived = done.last?.end?.outcome === 'arrived' && transferWords.success(done.last, project.name);
    notify(arrived || { tone: 'ok', title: one(names, 'tag.pushed', 'tag.pushed_many') });
    return true;
  };
  const bring = async (names: string[]) => {
    if (fetchReason) return false;
    const done = await rehearse({
      plan: { does: 'fetch_tags', names, remote },
      question: {
        title: one(names, 'tag.fetch_title', 'tag.fetch_many'),
        lines: [t('tag.fetch_text')],
        items: listed(names),
        confirm: t('tag.fetch'),
        easy: true,
      },
      nothing: t('tag.fetch_nothing'),
      act: (headers) => api.post(`${base}/fetch`, { names, remote }, headers),
    });
    if (!done) return false;
    await refresh();
    notify({ tone: 'ok', title: one(names, 'tag.fetched', 'tag.fetched_many') });
    return true;
  };
  const check = useCallback(
    () => void run({ name: 'check', project, operation: t('tag.sync_state') }, () => Promise.all([remotes.reload(), server.reload()])),
    [project, t, run, remotes.reload, server.reload],
  );
  return {
    project,
    tags,
    rows,
    /** The rows to show now. */
    shown: only ? rows.filter((row) => row.state === only) : rows,
    counts,
    only,
    show,
    server,
    remotes,
    compareWith: (name: string) => {
      localStorage.setItem(choice, name);
      keep(name);
    },
    /** Asks the server again. */
    check,
    signatures,
    signing: signing.data,
    offersPush: (row: TagRow) => row.here !== null && !isPublished(row),
    pushReason,
    fetchReason,
    canSign: (row: TagRow) => ready && row.here?.signature === null && !isPublished(row),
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
    push: (name: string) => run({ name: `push:${name}`, project, operation: t('tag.push_label', { tag: name }) }, () => push([name])),
    bring: (name: string) => run({ name: `fetch:${name}`, project, operation: t('tag.fetch_label', { tag: name }) }, () => bring([name])),
    /** First what cannot break anything. Stops where the user says no. True if all of it was done. */
    sync: async ({ fetched, pushed }: { fetched: string[]; pushed: string[] }) => {
      let done = false;
      await run({ name: 'sync', project, operation: t('tag.sync') }, async () => {
        done = (!fetched.length || (await bring(fetched))) && (!pushed.length || (await push(pushed)));
      });
      return done;
    },
    signTag: (tag: Tag) =>
      run({ name: `sign:${tag.name}`, project, operation: t('tag.sign') }, async () => {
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
      await run({ name: `delete:${tag.name}`, project, operation: t('tag.delete_label', { tag: tag.name }) }, async () => {
        const deleted = await api.post<TagObject>(`${base}/delete`, { name: tag.name });
        await refresh();
        notify({
          tone: 'ok',
          title: t('tag.deleted', { tag: tag.name }),
          action: {
            label: t('common.undo'),
            run: () => void api.post(`${base}/restore`, deleted).then(refresh).catch((error) => fail(error, undefined, { project: project.name, operation: t('common.undo') })),
          },
        });
      });
    },
    busy,
  };
}

export type Tags = ReturnType<typeof useTags>;
