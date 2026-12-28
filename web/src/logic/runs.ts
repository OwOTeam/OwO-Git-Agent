import { useState } from 'react';
import { api } from '../api/client';
import type { JobLog, Run, RunDetail, RunJob, RunPage, RunState, Workflow } from '../api/types';
import { useI18n } from '../i18n';
import { useResource } from '../lib/useResource';
import type { HubProps } from './hosting';
import { useLively, usePages } from './pages';
import { useAction, useShell } from './shell';

export const isOver = (state: RunState) => state !== 'waiting' && state !== 'approval' && state !== 'running';

/** Runs of GitHub Actions, newest first. */
export function useRuns({ project, repository, status }: HubProps) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/github`;
  const [onlyHere, setOnlyHere] = useState(false);
  const branch = onlyHere ? status.branch : null;
  const list = usePages(
    `${project.id}:${branch}`,
    (cursor) => api.get<RunPage>(`${base}/runs`, { branch, cursor }),
    (page) => page.runs,
    (item: Run) => item.id,
    (page) => page.runs.some((item) => !isOver(item.state)),
  );
  const [chosen, choose] = useState<number | null>(null);
  const workflows = useResource(project.id, () => api.get<Workflow[]>(`${base}/workflows`));
  const branches = [...new Set([status.branch, repository.default_branch])].filter((name) => name !== null);
  return {
    list,
    chosen: list.all.find((item) => item.id === chosen)?.id ?? chosen ?? list.all[0]?.id ?? null,
    choose,
    onlyHere,
    setOnlyHere,
    canFilter: status.branch !== null,
    startable: (workflows.data ?? []).filter((item) => item.active && item.by_hand),
    /** Without any workflow, an empty list has another reason. */
    noWorkflows: workflows.data?.length === 0,
    branches,
    busy,
    start: (workflow: Workflow, on: string) =>
      run({ name: 'start', project, operation: t('run.start_title') }, async () => {
        const { run: id } = await api.post<{ run: number }>(`${base}/workflows/${workflow.id}/start`, { branch: on });
        notify({ tone: 'ok', title: t('run.started', { workflow: workflow.name }) });
        await list.reload();
        choose(id || null);
      }),
  };
}

export type RunsState = ReturnType<typeof useRuns>;

export function useRun({ project }: HubProps, id: number, onChanged: () => Promise<void>) {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/github`;
  const detail = useLively(
    `${project.id}:${id}`,
    () => api.get<RunDetail>(`${base}/runs/${id}`),
    (found) => !isOver(found.run.state),
  );
  const [chosen, choose] = useState<number | null | undefined>();
  const jobs = detail.data?.jobs ?? [];
  // What went wrong is what people look for, so it is open from the start.
  const job = chosen === undefined ? jobs.find((item) => item.state === 'failed') : jobs.find((item) => item.id === chosen);
  const readable = job && isOver(job.state) && job.state !== 'skipped' ? job : undefined;
  const log = useResource(readable ? `${readable.id}` : null, () => api.get<JobLog>(`${base}/jobs/${readable!.id}/log`));
  const again = async (words: string) => {
    await Promise.all([detail.reload(), onChanged()]);
    notify({ tone: 'ok', title: t(words) });
  };
  return {
    detail,
    jobs,
    job,
    log: readable ? log : null,
    toggle: (item: RunJob) => choose(item.id === job?.id ? null : item.id),
    busy,
    canRerunFailed: jobs.some((item) => item.state === 'failed' || item.state === 'cancelled'),
    rerun: (onlyFailed: boolean) =>
      run({ name: onlyFailed ? 'failed' : 'all', project, operation: t(onlyFailed ? 'run.rerun_failed' : 'run.rerun') }, async () => {
        await api.post(`${base}/runs/${id}/rerun`, { only_failed: onlyFailed });
        await again('run.rerun_done');
      }),
    cancel: async () => {
      const agreed = await confirm({
        title: t('run.cancel_title'),
        lines: [t('run.cancel_text')],
        confirm: t('run.cancel'),
        caution: true,
      });
      if (!agreed) return;
      await run({ name: 'cancel', project, operation: t('run.cancel') }, async () => {
        await api.post(`${base}/runs/${id}/cancel`);
        await again('run.cancel_done');
      });
    },
  };
}
