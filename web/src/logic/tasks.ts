import { useCallback, useEffect, useRef, useState } from 'react';
import { api, toApiError } from '../api/client';
import type { AgentModel, Board, NewTask, Project, Task, TaskCheck, TaskChanges, FileDiff, TaskRoute } from '../api/types';
import { useI18n } from '../i18n';
import { inherited, lacksName } from '../lib/agentModels';
import { useKept } from '../lib/kept';
import { heldCard, seenBoard } from '../lib/numbering';
import { sameContent, useResource } from '../lib/useResource';
import { cardRequests } from './cardRequests';
import { takeHandover, useHandover } from './handover';
import { useAction, useShell } from './shell';
import { usePlans } from './plans';
import { refreshOnReserve, useTaskReserve } from './reserve';
import { blank, agentIssue, forTask, remembered, resumeDraft, sentDraft, type Choice, type Draft } from './taskDrafts';
import { taskLabel, type TaskList } from './taskList';
import { blockedRoute, resultFor, routedWish, useTaskModels, useTaskRoute } from './taskModels';
export { useTask, type TaskControl } from './taskControl';
export { agentIssue, forTask, isActive, isClosed, resumeDraft, sentDraft } from './taskDrafts';

/** The tasks of a project, and the one that is shown. */
export function useTasks(project: Project, list: TaskList, shown: boolean) {
  const { t } = useI18n();
  const { changeProject, notify, permit, settings, reloadSettings, reloadProjects } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/tasks`;
  const [chosen, choose] = useState<string | null>(null);
  const [drafts, setDrafts] = useKept<Draft[]>(`task:${project.id}`, []);
  const draft = drafts[0] ?? blank;
  const { text } = draft;
  const [writing, setWriting] = useState(!!draft.card || !!text);
  const usual = () => remembered(project, settings.default_agent ?? 'codex');
  const [choice, setChoice] = useState(usual);
  const catalog = useTaskModels(project, shown && (writing || list.data?.length === 0));
  const [picked, setRoute] = useState<TaskRoute | null | undefined>();
  const route = picked === undefined ? catalog.last ?? null : picked;
  const source = catalog.sources.find((one) => one.id === route?.provider);
  const { review, trial: lastTrial, stopTrial } = useTaskRoute(project, catalog);
  const trial = resultFor(lastTrial, route);
  const write = (value: boolean) => {
    if (!value && trial === 'running') stopTrial();
    setWriting(value);
  };
  const reserve = useTaskReserve(route ? undefined : choice.agent);
  const plans = usePlans();
  const agent = plans.data?.find((one) => one.agent === choice.agent);
  const missing = route ? null : agentIssue(agent);
  /** Only for this task. What should count for longer is saved for the project. */
  const [model, setModel] = useState<AgentModel | null>(null);
  const change = (part: Partial<Choice>) => {
    const next = forTask({ ...choice, ...part });
    // Each agent has models of its own.
    if (part.agent) setRoute(null);
    if (next.agent !== choice.agent) setModel(null);
    setChoice(next);
    localStorage.setItem(`owo-task-${project.id}`, JSON.stringify(next));
  };
  const [checks, setChecks] = useState(project.check !== null);
  const [check, setCheck] = useState<TaskCheck>(project.check ?? { command: '', rounds: 2 });
  const [visit, setVisit] = useState(0);
  const take = useCallback(() => {
    if (!shown) return;
    const handover = takeHandover(project.id);
    if (!handover) return;
    setVisit((last) => last + 1);
    if (handover.task) {
      choose(handover.task);
      setWriting(false);
      return;
    }
    setDrafts((old) => resumeDraft(old, { text: handover.text ?? '', card: handover.card ?? null, prefilled: true }));
    setWriting(true);
  }, [project.id, setDrafts, shown]);
  useEffect(take, [take]);
  useHandover(project.id, take);
  /** The check is switched on, and nobody has said which. A plan is not checked. */
  const lacksCheck = checks && choice.permission !== 'plan' && !check.command.trim();
  const lacksModel = route ? !route.model.trim() : lacksName(model);
  /** The model without a choice for this task. */
  const nextOf = (agent: Choice['agent']) => inherited(agent, project.agent_models, settings.agent_models);
  const blocked = !text.trim() || lacksCheck || lacksModel || !!reserve || !!missing ||
    (route ? !source || blockedRoute(source, route.model, choice.permission, !source.expanded, trial)
      : plans.loading || (picked === undefined && (catalog.loading || !!catalog.error)));
  const begin = () =>
    run('begin', async () => {
      if (blocked) return;
      const wanted = checks && check.command.trim() ? check : null;
      const wish: NewTask = {
        ...choice, model, text, seen_model: model ? null : nextOf(choice.agent).model,
        check: choice.permission === 'plan' ? null : wanted,
        card: draft.card?.id ?? null,
      };
      const preview = route && await review(route, choice.permission);
      if (route && !preview) return;
      const body = preview ? routedWish(wish, preview) : wish;
      const task = await permit(project, () => api.post<Task>(base, body, draft.card ? seenBoard(draft.card) : {})).catch(async (error) => {
        // Another window has decided something else. It is shown before anybody starts again.
        if (toApiError(error).code === 'agent_model_changed') await Promise.all([reloadSettings(), reloadProjects()]);
        // The next try begins from the card as it is now, or says that it has none.
        if (toApiError(error).code === 'file_changed' && draft.card) {
          const { card } = heldCard(await api.get<Board>(`/projects/${project.id}/board`), draft.card);
          setDrafts((old) => old.map((one) => one === draft ? { ...one, card } : one));
          if (!card) notify({ tone: 'attention', title: t('task.card_lost') });
        }
        return refreshOnReserve(error);
      });
      if (!task) return;
      // From here on it exists. What follows can fail, but nobody should have a
      // reason to start it a second time.
      const given = draft.card;
      setDrafts((old) => sentDraft(old, draft));
      setChoice(usual());
      setRoute(task.route ?? null);
      void catalog.reload();
      setModel(null);
      setWriting(false);
      choose(task.id);
      await list.reload();
      // Remembered for the project, like the way to work.
      if (choice.permission !== 'plan' && !sameContent(wanted, project.check)) await changeProject(project, { check: wanted });
      if (given && given.stage !== 'doing') {
        const { title, note } = given;
        await cardRequests(project.id).put(given, '', { title, note, stage: 'doing' });
      }
    });
  const all = list.data ?? [];
  const current = all.find((task) => task.id === chosen) ?? all[0];
  // The list begins with what has changed last. What is shown must not follow
  // that: somebody may be writing, or about to allow something.
  const newest = all[0]?.id;
  const isThere = all.some((task) => task.id === chosen);
  // A task that has just begun is not in the list yet. One that was is gone.
  const seenThere = useRef<string | null>(null);
  useEffect(() => {
    if (isThere) seenThere.current = chosen;
    else if (newest && (chosen === null || seenThere.current === chosen)) choose(newest);
  }, [newest, chosen, isThere]);
  const retryTrial = () => route && run('trial', async () => {
    await review(route, choice.permission, undefined, false, true);
  });
  return {
    retryTrial,
    project, list, all, current, visit,
    choose: (id: string) => {
      choose(id);
      write(false);
    },
    /** Without any task, the first one is what the user came for. */
    writing: writing || (list.data !== undefined && !all.length),
    setWriting: write,
    text,
    setText: (text: string) => setDrafts((old) => !text && !draft.card && old.length <= 1 ? [] : [{ card: draft.card, text }, ...old.slice(1)]),
    missing, blocked,
    choice, reserve, change, route, setRoute, taskLabel, catalog, source, trial, stopTrial, needsCatalog: picked === undefined,
    model, setModel, nextOf, lacksModel,
    checks, setChecks, check, setCheck, lacksCheck,
    begin,
    busy: busy !== null,
  };
}

export type TasksState = ReturnType<typeof useTasks>;

/** What a task did to one file. */
export function useTaskDiff(project: Project, task: string, changes: TaskChanges | undefined, path: string | null) {
  const file = changes?.files.find((item) => item.path === path) ?? changes?.files[0];
  const base = `/projects/${project.id}/tasks/${task}/diff`;
  const diff = useResource(
    changes && file ? `${base} ${changes.now} ${file.path}` : null,
    () => api.get<FileDiff>(base, { now: changes!.now, path: file!.path, old_path: file!.old_path }),
    0,
  );
  return { file, diff };
}
