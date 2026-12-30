import { useCallback, useEffect, useRef, useState } from 'react';
import { api, toApiError } from '../api/client';
import { rehearsed, type Decision, type Forecast, type OperationStep, type Pending, type StepRequest } from '../api/forecast';
import type { Outcome, Project, Status, Summary } from '../api/types';
import { useI18n } from '../i18n';
import { announce, useChanged } from '../lib/changed';
import { sameContent, useResource } from '../lib/useResource';
import { useBoardParts, type BoardPart } from './boardParts';
import { useGoToCommit } from './goto';
import { useHandover, wantsHandover } from './handover';
import { useLamp } from './lamps';
import { wantsAssistant } from './openAssistant';
import { showsDesks, useOnlyDesksOf, useOpenDesks, wantsDesks } from './openDesks';
import { openTab, useOpenTab } from './openTab';
import { useFetchOf, usePullOf } from './pull';
import { usePush } from './push';
import { afterAbort, changedPaths } from './restore';
import { useSecretCheck } from './secrets';
import { useTurnCheck } from './submodules';
import { clearDraft, draftOf, draftText, useWriter } from './writer';
import { useAction, useShell } from './shell';
import { syncAvailability } from './syncAvailability';
import { useSyncButtons } from './syncButtons';
import { tasksWaiting, useTaskList } from './taskList';
import { useTransferWords } from './transferWords';
import { useFamily } from './trees';

export type Tab = 'conflicts' | 'changes' | 'history' | 'branches' | 'file' | 'board' | 'wiki' | 'github';

/** What fits along the bottom of a phone. The rest is one step further away. */
const EVERY_DAY: Tab[] = ['conflicts', 'changes', 'history', 'branches'];

export const splitTabs = (tabs: Tab[]) => ({
  first: tabs.filter((tab) => EVERY_DAY.includes(tab)),
  more: tabs.filter((tab) => !EVERY_DAY.includes(tab)),
});

/** A file chosen in the tree. `at` tells apart choosing the same one twice. */
export interface OpenedFile {
  path: string;
  at: number;
  /** The heading somebody wants to see, by its address. */
  heading?: string;
}

/** One project: its state, the open tab and the contact with its remote. */
export function useProject(
  project: Project,
  summary: Summary | undefined,
  onChanged: () => Promise<void>,
  file: OpenedFile | null,
) {
  const { t, ago } = useI18n();
  const { notify } = useShell();
  const fetchOf = useFetchOf();
  const take = usePullOf();
  const send = usePush(project);
  const { busy, run } = useAction();
  const words = useTransferWords();
  // Tasks and the board belong to the project, whichever of its folders is open.
  const home = useFamily().home(project).id;
  const [cameToBoard] = useState(() => wantsDesks(home) || wantsHandover(home));
  /** A lamp or an answer brought us here. A previous file or conflict must not cover it. */
  const [came] = useState(() => (cameToBoard || wantsAssistant(project.id) ? { fileAt: file?.at } : null));
  useOnlyDesksOf(home);
  const [chosen, chooseTab] = useState<Tab>(cameToBoard ? 'board' : 'changes');
  const chosenView = useRef(chosen);
  chosenView.current = chosen;
  const boardParts = useBoardParts(home);
  const { bring, reset } = boardParts;
  useEffect(() => showsDesks(home), [home]);
  const setTab = useCallback((next: Tab, part?: BoardPart) => {
    if (next === 'board' && part) bring(part);
    else if (next !== chosenView.current && (next === 'board' || chosenView.current === 'board')) reset();
    chooseTab(next);
  }, [bring, reset]);
  /** Branch whose merge or rebase is being considered. */
  const [source, setSource] = useState<string | null>(null);
  const base = `/projects/${project.id}`;
  const status = useResource(project.id, () => api.get<Status>(`${base}/status`), 4000, sameContent);
  const { reload } = status;
  useChanged(
    project.id,
    useCallback(() => Promise.all([reload(), onChanged()]), [reload, onChanged]),
  );
  /** After every action, also a failed one. The other views hear of it, too. */
  const refresh = useCallback(() => announce(project.id), [project.id]);

  const data = status.data;
  // Somebody else may commit or switch branches, for example in a terminal.
  const place = data && `${data.branch} ${data.head}`;
  const known = useRef(place);
  useEffect(() => {
    if (known.current && place && known.current !== place) void refresh();
    known.current = place;
  }, [place, refresh]);
  const conflicts = data?.conflicts.length ?? 0;
  const hasConflicts = conflicts > 0;
  // Conflicts come to the front when they appear, wherever the user is.
  const isKnown = data !== undefined;
  const keepsTab = useRef(came !== null);
  useEffect(() => {
    if (!isKnown) return;
    if (hasConflicts && !keepsTab.current) setTab('conflicts');
    keepsTab.current = false;
  }, [hasConflicts, isKnown, setTab]);
  useHandover(home, useCallback(() => setTab('board', 'tasks'), [setTab]));
  useGoToCommit(home, useCallback(() => setTab('history'), [setTab]));
  useOpenTab(project.id, home, setTab);
  useOpenDesks(home, useCallback((desk?: string | null) => {
    bring('desks', desk);
    chooseTab('board');
  }, [bring]));
  // A file that is chosen in the tree is what the user wants to see.
  const fileAt = file?.at;
  useEffect(() => {
    if (fileAt !== undefined && fileAt !== came?.fileAt) setTab('file');
  }, [fileAt, came, setTab]);
  const gone = (chosen === 'conflicts' && !hasConflicts) || (chosen === 'file' && !file);
  const tab: Tab = gone ? 'changes' : chosen;
  const lamp = useLamp(home);
  const taskList = useTaskList(home, tab === 'board', lamp);
  const waitingTasks = tasksWaiting(taskList.data);
  const tabs: Tab[] = [
    ...(hasConflicts ? (['conflicts'] as const) : []),
    'changes',
    'history',
    'branches',
    ...(file ? (['file'] as const) : []),
    'board',
    'wiki',
    'github',
  ];

  const reasons = syncAvailability(t, data ?? (status.error ? null : undefined));
  const fetch = () =>
    run({ name: 'fetch', project, operation: t('sync.fetch') }, async () => {
      if (reasons.fetch) return;
      const { last } = await fetchOf(project, { again: fetch }).finally(refresh);
      const said = words.success(last, project.name);
      if (said) notify(said);
    });
  const pull = () =>
    run({ name: 'pull', project, operation: t('sync.pull') }, async () => {
      if (reasons.pull) return;
      try {
        const done = await take(project, data?.branch ?? '', data?.upstream ?? '', { again: pull });
        if (done) notify(words.success(done.last, project.name) ?? { tone: 'ok', title: t('sync.pulled') });
      } catch (reason) {
        // Both sides have new commits: a decision, not a failure.
        if (toApiError(reason).code !== 'git_diverged' || !data?.upstream) throw reason;
        setSource(data.upstream);
      } finally {
        await refresh();
      }
    });
  const push = () =>
    run({ name: 'push', project, operation: t('sync.push') }, async () => {
      if (reasons.push) return;
      const done = await send({ replace: true, again: push, fetch }).finally(refresh);
      if (done) notify(words.success(done.last, project.name) ?? { tone: 'ok', title: t('sync.pushed') });
    });

  const sync = useSyncButtons(project, { data, busy, reasons, run: { fetch, pull, push } });

  const changed = data ? new Set([...data.staged, ...data.unstaged].map((file) => file.path)).size : 0;
  const fetchState = summary?.fetch_error
    ? t(`error.${summary.fetch_error}`)
    : summary?.fetched_at
      ? t('sync.fetched', { ago: ago(summary.fetched_at) })
      : undefined;
  return {
    status,
    data,
    refresh,
    tab,
    tabs,
    setTab,
    boardParts,
    taskList,
    /** Numbers next to the names of views. */
    count: (name: Tab) => (name === 'board' ? waitingTasks : name === 'conflicts' ? conflicts : name === 'changes' ? changed : 0),
    conflicts,
    changed,
    source,
    setSource,
    /** Something else must not start now. */
    busy: busy !== null,
    sync,
    fetchState,
    branchName: data && (data.branch ?? data.operation?.branch ?? t('branch.detached')),
  };
}

export type ProjectState = ReturnType<typeof useProject>;

/** A merge or rebase that waits for the user. */
export function useOperation(project: Project, status: Status, refresh: () => Promise<void>) {
  const { t } = useI18n();
  const { notify, ask, confirm } = useShell();
  const check = useSecretCheck();
  const checkTurns = useTurnCheck();
  const key = draftOf(project.id, status);
  const writer = useWriter(key);
  const base = `/projects/${project.id}`;
  const { busy, run } = useAction();
  const operation = status.operation!;
  const left = status.conflicts.length;
  const more = operation.kind === 'rebase' && operation.step !== null && operation.total !== null && operation.step < operation.total;
  /** What the button does: it saves a commit, and a rebase may have more of them. */
  const finish = t(more ? 'operation.next_commit' : `operation.finish_${operation.kind}`);
  const review = async (pending: Pending): Promise<Decision | null> => {
    const choice = await ask({
      title: t('operation.unstaged'),
      lines: [],
      items: pending.paths,
      options: [
        { id: 'back', label: t('operation.review') },
        { id: 'stage', label: t('operation.stage_finish') },
        { id: 'staged', label: t('operation.staged_only'), hint: t('operation.excluded') },
      ],
      confirm: t('common.next'),
    });
    if (!choice || choice.option === 'back') return null;
    return { pending, stage: choice.option === 'stage' };
  };

  const perform = async (name: OperationStep): Promise<Outcome | null> => {
    const continuing = name === 'continue';
    if (continuing && operation.kind === 'merge' && writer.writing) {
      notify({ tone: 'info', title: t('commit.wait_writing') });
      return null;
    }
    const message = continuing && operation.kind === 'merge' ? draftText(key, status) : undefined;
    if (message !== undefined && !message.trim()) {
      notify({ tone: 'attention', title: t('error.empty_message') });
      return null;
    }
    let decision: Decision | null = null;
    for (let round = 1; ; round++) {
      const body: StepRequest = { step: name, message, decision };
      try {
        const forecast = await api.post<Forecast>(`${base}/forecast`, { does: 'step', ...body });
        if (forecast.pending && !decision) {
          decision = await review(forecast.pending);
          if (!decision) return null;
          continue;
        }
        const groups = name === 'abort' ? afterAbort(t, forecast, status) : undefined;
        const notice = decision ? t(decision.stage ? 'operation.included' : 'operation.excluded') : t(`operation.${name}_text`);
        const lost = groups ? t('operation.abort_warning') : notice;
        const lines = [name === 'abort' && !operation.resolved ? t('operation.abort_plain') : lost];
        if (message) lines.push(message);
        const agreed = await confirm({
          title: groups ? t('operation.abort') : t(`operation.${name}_title`),
          lines,
          groups,
          items: decision?.pending.paths,
          confirm: decision ? t(decision.stage ? 'operation.stage_finish' : 'operation.staged_only') : continuing ? finish : t(`operation.${name}`),
          easy: continuing && !decision,
          danger: !continuing,
          forecast, project,
        });
        if (!agreed) return null;
        const accepted: string[] = [];
        if (message !== undefined || decision?.stage) {
          const turns = await checkTurns(project, status);
          const secrets = turns && await check(project, { before: 'commit' });
          if (!turns || !secrets) return null;
          accepted.push(...turns, ...secrets);
          if (decision?.stage) {
            for (const path of decision.pending.paths) {
              const more = await check(project, { before: 'commit_file', path }, accepted);
              if (!more) return null;
              if (more !== accepted) accepted.push(...more);
            }
          }
        }
        return await api.post<Outcome>(`${base}/operation`, { ...body, accepted }, rehearsed(forecast.seen));
      } catch (reason) {
        if (toApiError(reason).code !== 'git_state_changed' || round >= 4) throw reason;
        decision = null;
        notify({ tone: 'info', title: t('rehearse.changed') });
      }
    }
  };
  const step = (name: OperationStep) =>
    run({ name, project, operation: name === 'continue' ? finish : t(`operation.${name}`) }, async () => {
      try {
        const done = await perform(name);
        if (!done) return;
        if (operation.kind === 'merge') clearDraft(key);
        if (name === 'abort') {
          const current = await api.get<Status>(`${base}/status`).catch(() => null);
          const paths = current ? changedPaths(current) : [];
          if (!current || current.operation || paths.length) {
            notify({
              tone: 'attention',
              title: t(!current || current.operation ? 'operation.abort_unknown' : 'operation.abort_check'),
              detail: paths.join('\n'),
              open: paths.length > 0,
              stays: true,
              action: { label: t('storing.pending_show'), run: () => openTab(project, 'changes') },
            });
            return;
          }
        }
        const stopped = done.result === 'conflicts';
        notify({
          tone: stopped ? 'attention' : 'ok',
          title: t(stopped ? 'operation.next_conflict' : `operation.${name}_done`),
        });
      } finally {
        await refresh();
      }
    });
  return {
    busy,
    left,
    finish,
    canSkip: operation.kind !== 'merge',
    title: t(`operation.${operation.kind}`),
    progress:
      operation.step === null ? '' : t('operation.step', { step: operation.step, total: operation.total ?? '?' }),
    state: left ? t('operation.left', { count: left }) : t('operation.ready'),
    proceed: () => step('continue'),
    skip: () => step('skip'),
    abort: () => step('abort'),
  };
}
