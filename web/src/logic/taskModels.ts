import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Cloud, HardDrive } from 'lucide-react';
import { api, ApiError, toApiError } from '../api/client';
import type { NewTask, Project, RoutedTask, TaskModels, TaskPermission, TaskPreview, TaskRoute, TaskSource, TaskSummary, ToolTrial } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { canChat, isPassedOn } from '../lib/usage';
import { useResource } from '../lib/useResource';
import { announceUsage, useModelsChanged } from '../lib/changed';
import { allSaved } from '../lib/inTurn';
import { useShell } from './shell';

import { taskLabel } from './taskList';
export { taskLabel } from './taskList';

export function canAdopt(task: RoutedTask) {
  return task.result !== 'nothing_done';
}

export function taskSources(models: TaskModels | undefined, query = '', current?: TaskRoute | null) {
  const match = query.trim().toLowerCase();
  // A name that looks like a non-chat model can still belong to a saved route.
  const kept = (provider: string, model: string) =>
    sameRoute(models?.last, { provider, model }) || sameRoute(current, { provider, model });
  return (models?.sources ?? []).filter((item) => item.id !== 'chatgpt').map((source) => ({
    ...source,
    icon: source.local && !isPassedOn(source.models[0]?.model ?? '') ? HardDrive : Cloud,
    models: source.models.filter(({ model }) => (canChat(model) || kept(source.id, model)) &&
      `${source.name} ${model}`.toLowerCase().includes(match)),
  })).filter((source) => !match || source.models.length || source.name.toLowerCase().includes(match));
}

export const sameRoute = (left: TaskRoute | null | undefined, right: TaskRoute) =>
  left?.provider === right.provider && left.model === right.model;

export function routeReason(source: TaskSource, model?: string) {
  const row = source.models.find((m) => m.model === model);
  if (row?.trial?.result === 'unsupported') return 'relay_protocol';
  return row?.reason ?? source.reason;
}

export const asksConsent = (reason: string | null) => reason === 'ai_consent_needed' || reason === 'agent_consent_needed';

export function needsLocalCheck(source: TaskSource, model: string) {
  return source.this_computer && !isPassedOn(model) && (!source.reason || asksConsent(source.reason)) &&
    source.models.some((row) => row.model === model && row.payer === 'unknown') &&
    routeReason(source, model) === 'ai_local_only';
}

export function unavailableModel(source: TaskSource, model: string, mayCheckLocally = false) {
  const reason = routeReason(source, model);
  if (asksConsent(reason) || (mayCheckLocally && needsLocalCheck(source, model))) return false;
  return !!reason || !source.available || source.models.find((row) => row.model === model)?.available === false;
}

export function blockedRoute(source: TaskSource, model: string, permission: TaskPermission, mayCheckLocally = false,
  latest?: ReturnType<typeof resultFor>) {
  const trial = latest ?? source.models.find((row) => row.model === model)?.trial;
  return failedTrial(trial ?? undefined) || !source.permissions.find((one) => one.permission === permission)?.available ||
    !model.trim() || unavailableModel(source, model, mayCheckLocally);
}

export function routedWish(wish: NewTask, preview: TaskPreview): NewTask {
  return { ...wish, agent: preview.agent, route: preview.route, seen_route: preview.seen_route, model: null, seen_model: null };
}

export function routeWarnings(preview: TaskPreview, t: Translate, showContext = true) {
  const lines = [t(`task.route_${preview.payer}`)];
  if (preview.will_try) lines.push(t(preview.payer === 'local' ? 'task.try_local' : 'task.try_metered'));
  if (showContext && preview.warnings.includes('small_context')) lines.push(t('task.small_context', { tokens: preview.context.tokens }));
  return lines;
}

type Entry = { loading: true } | { loading: false; source?: TaskSource; error?: ApiError };

/** Keep each expanded list while the panel is open and its source is unchanged. */
export function useTaskModels(project: Project, open: boolean, current?: Pick<TaskSummary, 'id' | 'route'>) {
  const task = current?.id;
  const { settings: { default_provider } } = useShell();
  const base = `/projects/${project.id}/task-models`;
  const settings = `${base}:${task ?? ''}:${project.ai_policy}:${project.agent_policy}:${default_provider}`;
  const result = useResource(open ? settings : null, async () => {
    await allSaved();
    return api.get<TaskModels>(base, { task });
  });
  useModelsChanged(result.reload);
  const scope = `${settings}:${result.data?.revision}`;
  const asked = useMemo(() => new Set<string>(), [scope]);
  const [lists, setLists] = useState<Record<string, Entry>>({});
  useEffect(() => {
    setLists((old) => Object.fromEntries(Object.entries(old).filter(([key]) => key.startsWith(scope + ':'))));
  }, [scope]);
  const expand = useCallback((provider: string) => {
    const key = `${scope}:${provider}`;
    if (asked.has(key)) return;
    asked.add(key);
    setLists((old) => ({ ...old, [key]: { loading: true } }));
    void api.get<TaskModels>(base, { provider, task }).then(
      (data) => {
        if (data.revision !== result.data?.revision) {
          void result.reload();
          return;
        }
        setLists((old) => ({ ...old, [key]: { loading: false, source: data.sources.find((one) => one.id === provider) } }));
      },
      (error) => setLists((old) => ({ ...old, [key]: { loading: false, error: toApiError(error) } })),
    );
  }, [asked, base, task, scope, result.data?.revision, result.reload]);
  const sources = taskSources(result.data, '', current?.route).map((source) => {
    const entry = lists[`${scope}:${source.id}`];
    const extra = source.available && entry && !entry.loading ? entry.source : undefined;
    const listed = extra?.models.filter(({ model }) => canChat(model)) ?? [];
    const models = [...listed, ...source.models.filter((row) => !listed.some(({ model }) => model === row.model))];
    return {
      ...source,
      payer: extra?.payer ?? source.payer,
      loading: entry?.loading ?? false,
      expanded: !!extra,
      list_error: (entry && !entry.loading && entry.error?.code) || extra?.list_error || source.list_error,
      models,
    };
  });
  const reopen = () => {
    asked.clear();
    if (!result.loading) void result.reload();
  };
  return { ...result, scope, sources, expand, reopen, last: result.data?.last };
}

export type TaskCatalog = ReturnType<typeof useTaskModels>;
export type ListedSource = TaskCatalog['sources'][number];

/** Submit exactly the selection the user confirmed, without project content. */
export const tryTools = ({ route, seen_route }: TaskPreview, signal?: AbortSignal) =>
  api.post<ToolTrial>('/agents/tries', { ...route, seen_route }, undefined, signal);

export function useTaskRoute(project: Project, catalog: TaskCatalog) {
  const { permit, confirm } = useShell();
  const { t } = useI18n();
  const [trial, setTrial] = useState<{ route: TaskRoute; result: ToolTrial | 'running' | 'stopped' }>();
  const running = useRef<AbortController | null>(null);
  useEffect(() => {
    setTrial(undefined);
    return () => running.current?.abort();
  }, [catalog.scope]);
  const base = `/projects/${project.id}`;
  const review = async (choice: TaskRoute, permission: TaskPermission, task?: string, resume = !!task, testOnly = false) => {
    if (running.current) return null;
    const preview = () =>
      api.post<TaskPreview>(`${base}/task-models/preview`, { route: choice, permission, task });
    // The agent and cloud permissions are separate decisions.
    const shown = await permit(project, () => permit(project, preview));
    if (!shown) return null;
    if (shown.trial?.result === 'unsupported') {
      setTrial({ route: choice, result: shown.trial });
      return null;
    }
    if (shown.will_try || shown.trial?.result === 'unavailable') {
      const ok = await confirm({
        title: taskLabel({ ...shown, provider_name: shown.name }),
        lines: routeWarnings(shown, t, !task),
        confirm: t('task.try_model'),
      });
      if (!ok) return null;
      const controller = new AbortController();
      running.current = controller;
      setTrial({ route: choice, result: 'running' });
      try {
        const result = await tryTools(shown, controller.signal);
        if (!controller.signal.aborted) {
          setTrial({ route: choice, result });
          void catalog.reload();
        }
      } catch (error) {
        if (!controller.signal.aborted) {
          const { code } = toApiError(error);
          if (code === 'relay_choice_changed') {
            void catalog.reload();
            setTrial(undefined);
            throw error;
          }
          setTrial({ route: choice, result: { result: 'unavailable', reason: code, context: shown.context, warnings: [] } });
        }
      } finally {
        running.current = null;
        announceUsage();
      }
      return null;
    }
    if (testOnly) {
      if (shown.trial) setTrial({ route: choice, result: shown.trial });
      return null;
    }
    const ok = await confirm({
      title: taskLabel({ ...shown, provider_name: shown.name }),
      lines: routeWarnings(shown, t, !task),
      confirm: t(resume ? 'task.route_resume' : 'task.route_confirm'),
    });
    return ok ? shown : null;
  };
  return {
    trial,
    stopTrial: () => {
      running.current?.abort();
      setTrial((old) => old && { ...old, result: 'stopped' });
    },
    review,
  };
}

export function resultFor(trial: ReturnType<typeof useTaskRoute>['trial'], route: TaskRoute | null) {
  return trial && sameRoute(route, trial.route) ? trial.result : undefined;
}

export const failedTrial = (trial: ReturnType<typeof resultFor>) =>
  typeof trial === 'object' && (trial.result === 'no' || trial.result === 'unsupported');
