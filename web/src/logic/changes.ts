import { useEffect, useRef, useState } from 'react';
import { api } from '../api/client';
import type { FileChange, FileDiff, Hunk, Project, Status } from '../api/types';
import { useI18n } from '../i18n';
import { useChanged } from '../lib/changed';
import { shortcut } from '../lib/platform';
import { canStage } from '../lib/submodules';
import { useResource } from '../lib/useResource';
import { someOf, useAgree } from './agree';
import { changedFile } from './content';
import { useEditing } from './editing';
import { openTab } from './openTab';
import { useSecretCheck } from './secrets';
import { useAction, useShell } from './shell';
import { useTurnCheck } from './submodules';
import { useTools } from './tools';
import { useWriter } from './writer';

interface Selection {
  path: string;
  staged: boolean;
}

/** The change that another view leads to, until this one has opened. */
let wanted: (Selection & { project: string }) | null = null;

/** Shows what changed in a file: here, as long as it is not committed, and otherwise its history. */
export function useShowChange(project: Project) {
  const tools = useTools();
  const { run } = useAction();
  return (path: string) =>
    run('show', async () => {
      const { staged, unstaged } = await api.get<Status>(`/projects/${project.id}/status`);
      const isIn = (files: FileChange[]) => files.some((file) => file.path === path);
      if (!isIn(unstaged) && !isIn(staged)) return tools.open({ kind: 'file', project, path, view: 'history' });
      wanted = { project: project.id, path, staged: !isIn(unstaged) };
      openTab(project, 'changes');
    });
}

/** Changed files, the difference of the selected one, and what to do with them. */
export function useChanges(project: Project, status: Status, refresh: () => Promise<void>) {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const agree = useAgree();
  const { open } = useTools();
  const { busy, run } = useAction();
  const { writing } = useWriter(messageOf(project));
  const [chosen, setChosen] = useState<Selection | null>(() => (wanted?.project === project.id ? wanted : null));
  useEffect(() => void (wanted = null), []);
  const base = `/projects/${project.id}`;

  const list = (staged: boolean) => (staged ? status.staged : status.unstaged);
  const exists = chosen && list(chosen.staged).some((file) => file.path === chosen.path);
  const first = status.unstaged[0] ?? status.staged[0];
  const left = status.conflicts.length;
  const selection: Selection | null = exists
    ? chosen
    : first
      ? { path: first.path, staged: !status.unstaged.length }
      : null;
  const file = selection && list(selection.staged).find((item) => item.path === selection.path);
  const untracked = file?.kind === 'untracked';
  const diff = useResource(
    selection && `${project.id}:${selection.staged}:${selection.path}`,
    () => api.get<FileDiff>(`${base}/diff`, { path: selection!.path, staged: selection!.staged, untracked }),
    4000,
    (old, fresh) => old.version === fresh.version,
  );

  useChanged(project.id, diff.reload);

  const act = (name: string, action: () => Promise<unknown>) =>
    run(name, async () => {
      await action();
      await refresh();
    });
  const move = async (all: FileChange[], stage: boolean) => {
    if (writing) return;
    const files = stage ? all.filter(canStage) : all;
    if (!files.length) return notify({ tone: 'info', title: t('submodules.stage_inside') });
    const name = stage ? 'stage' : 'unstage';
    const agreed = await agree({
      title: t(`changes.${name}_title`, { count: files.length }),
      lines: [t(`changes.${name}_text`)],
      items: someOf(files.map((item) => item.path)),
      confirm: t(`changes.${name}`),
    });
    if (!agreed) return;
    await act(name, () => {
      // A rename is two entries for Git, so both names have to move.
      const paths = files.flatMap((item) => (item.old_path ? [item.old_path, item.path] : [item.path]));
      return api.post(`${base}/${name}`, { paths });
    });
  };
  const discard = async (all: FileChange[]) => {
    // For a submodule, it means going back to the commit that is noted. Its own window says what that does.
    const submodules = all.filter((item) => item.submodule).map((item) => item.path);
    const submodulesToo = () => submodules.length > 0 && open({ kind: 'update_submodules', project, paths: submodules });
    const files = all.filter((item) => !item.submodule);
    if (!files.length) return void submodulesToo();
    const agreed = await confirm({
      title: t('changes.discard_title', { count: files.length }),
      lines: [t('changes.discard_text'), ...(submodules.length ? [t('changes.discard_submodules', { count: submodules.length })] : [])],
      items: someOf(files.map((item) => item.path)),
      confirm: t('changes.discard'),
      danger: true,
    });
    if (!agreed) return;
    const paths = (wanted: boolean) =>
      files.filter((item) => (item.kind === 'untracked') === wanted).map((item) => item.path);
    const done = await act('discard', async () => {
      const { moved_to } = await api.post<{ moved_to: string | null }>(`${base}/discard`, {
        tracked: paths(false),
        untracked: paths(true),
      });
      notify({
        tone: 'ok',
        title: t('changes.discarded'),
        detail: moved_to ? t('changes.moved_to', { folder: moved_to }) : undefined,
      });
    });
    if (done) submodulesToo();
  };
  const moveHunk = async (hunk: Hunk) => {
    if (writing) return;
    const { path, staged } = selection!;
    const name = staged ? 'unstage' : 'stage';
    const agreed = await agree({
      title: t(`changes.${name}_hunk_title`),
      lines: [t(`changes.${name}_text`)],
      items: [`${path} ${hunk.header}`],
      confirm: t(`changes.${name}`),
    });
    if (!agreed) return;
    await act(hunk.fingerprint, () =>
      api.post(`${base}/hunk`, { path, fingerprint: hunk.fingerprint, unstage: staged }),
    );
  };

  // What is staged can only be edited while the folder holds the same.
  const alsoUnstaged = status.unstaged.some((item) => item.path === file?.path);
  const { shown, editing } = useEditing({
    project,
    path: file?.path,
    staged: Boolean(selection?.staged),
    diff: diff.data,
    allowed: Boolean(file) && !file!.submodule && !['deleted', 'type_changed'].includes(file!.kind) && !(selection!.staged && (alsoUnstaged || writing)),
    onSaved: refresh,
  });
  const head = status.head ? { place: 'commit' as const, commit: status.head } : null;

  return {
    /** What to say when there is no list. Files in conflict are not part of it. */
    empty: first
      ? null
      : {
          left,
          title: left ? t('changes.in_conflict', { count: left }) : t('changes.clean'),
          hint: t(left ? 'changes.in_conflict_hint' : 'changes.clean_hint'),
        },
    selection,
    select: (path: string, staged: boolean) => setChosen({ path, staged }),
    diff: { ...diff, data: shown },
    editing,
    /** Both versions of the selected file, for previews. */
    file:
      file &&
      shown &&
      (selection!.staged
        ? changedFile(file, head, { place: 'staged' }, shown.version)
        : changedFile(file, { place: 'staged' }, { place: 'folder' }, shown.version)),
    busy,
    /** Why nothing can be staged or unstaged now: a model is describing exactly what is staged. */
    fixed: writing ? t('commit.wait_writing') : undefined,
    stage: (files: FileChange[]) => move(files, true),
    unstage: (files: FileChange[]) => move(files, false),
    discard,
    moveHunk,
    /** Parts of new, renamed and binary files cannot be staged on their own. */
    canSplit: Boolean(selection) && !untracked && !diff.data?.binary && file?.kind !== 'renamed' && !file?.submodule,
  };
}

/** What a model writes for a project goes by this name. */
const messageOf = (project: Project) => `commit:${project.id}`;
const draftOf = (project: Project) => `owo-draft-${project.id}`;

/** The fields with a message that are open now, by project. */
const fields = new Map<string, (text: string) => void>();

/** Puts a message into the field of a project, or keeps it until somebody opens that. */
function putMessage(project: Project, text: string) {
  const show = fields.get(project.id);
  if (show) show(text);
  else if (text) localStorage.setItem(draftOf(project), text);
  else localStorage.removeItem(draftOf(project));
}

/** The message being written, kept per project until it is committed. */
export function useCommit(project: Project, status: Status, refresh: () => Promise<void>) {
  const { t } = useI18n();
  const { settings, assist, notify } = useShell();
  const agree = useAgree();
  const check = useSecretCheck();
  const checkTurns = useTurnCheck();
  const { busy, run } = useAction();
  const draftKey = draftOf(project);
  const writer = useWriter(messageOf(project));
  const [message, setMessage] = useState(() => localStorage.getItem(draftKey) ?? '');
  const [amend, setAmend] = useState(false);
  /** The message of the last commit, while it stands there to be changed. */
  const borrowed = useRef<string | null>(null);
  const amending = useRef(false);

  useEffect(() => {
    fields.set(project.id, setMessage);
    return () => {
      if (fields.get(project.id) === setMessage) fields.delete(project.id);
    };
  }, [project.id]);
  // A half-written message survives switching projects and closing the window.
  // Half an answer does not: it is only shown, and until it is complete, this stays the old text.
  useEffect(() => {
    if (message && message !== borrowed.current) localStorage.setItem(draftKey, message);
    else localStorage.removeItem(draftKey);
  }, [draftKey, message]);

  const changeAmend = (next: boolean) => {
    setAmend(next);
    amending.current = next;
    if (!next) {
      // It belongs to the last commit, and not to a new one.
      if (message === borrowed.current) setMessage('');
      borrowed.current = null;
    } else if (!message.trim()) {
      void run('last', async () => {
        const last = await api.get<{ message: string }>(`/projects/${project.id}/commits/HEAD`);
        if (!amending.current) return;
        borrowed.current = last.message;
        setMessage(last.message);
      });
    }
  };
  const suggest = () =>
    run('suggest', async () => {
      const before = message;
      await writer.start(async (show, signal) => {
        const text = await assist<string>(project, 'commit-message', { language: settings.commit_language }, show, signal);
        if (!text) return;
        const away = !fields.has(project.id);
        putMessage(project, text);
        const replaced = before.trim() !== '' && before !== text;
        if (!away && !replaced) return;
        notify({
          tone: 'ok',
          title: away ? t('commit.written', { name: project.name }) : t('commit.replaced'),
          detail: away && replaced ? t('commit.replaced') : undefined,
          action: replaced ? { label: t('common.undo'), run: () => putMessage(project, before) } : undefined,
        });
      });
    });
  // Git refuses any commit until then, also without an operation: a stash that was brought back stops like that.
  const blocked = status.conflicts.length > 0;
  const ready = message.trim() !== '' && (status.staged.length > 0 || amend) && !status.operation && !blocked && !writer.writing;
  const commit = async () => {
    if (!ready || busy) return;
    const agreed = await agree({
      title: t(amend ? 'commit.amend_title' : 'commit.title', { branch: status.branch ?? 'HEAD' }),
      lines: [message.trim().split('\n')[0]!],
      items: someOf(status.staged.map((file) => file.path)),
      confirm: t(amend ? 'commit.button_amend' : 'commit.confirm'),
    });
    if (!agreed) return;
    await run('commit', async () => {
      const turns = await checkTurns(project, status);
      const accepted = turns && (await check(project, { before: amend ? 'amend' : 'commit' }));
      if (!accepted) return;
      await api.post(`/projects/${project.id}/commits`, { message, amend, accepted: [...turns, ...accepted] });
      setMessage('');
      setAmend(false);
      amending.current = false;
      borrowed.current = null;
      await refresh();
      notify({ tone: 'ok', title: t('commit.done') });
    });
  };
  const staged = status.staged.length;
  return {
    /** While a model writes, what it has so far. The old message comes back if it is stopped. */
    message: writer.text || message,
    setMessage,
    writing: writer.writing,
    stopWriting: writer.stop,
    amend,
    setAmend: changeAmend,
    canAmend: status.head !== null,
    amendsPublished: amend && status.upstream !== null && status.ahead === 0,
    suggest,
    canSuggest: staged > 0,
    commit,
    ready,
    /** Shown over the button. */
    hint: writer.writing ? t('commit.wait_writing') : staged ? shortcut('Enter') : t('commit.needs_staged'),
    /** Why nothing can be committed now. An operation has its own bar for that. */
    blocked: blocked && !status.operation ? t('commit.needs_resolved') : null,
    busy,
    label: t(amend ? 'commit.button_amend' : staged ? 'commit.button' : 'commit.button_none', { count: staged }),
  };
}
