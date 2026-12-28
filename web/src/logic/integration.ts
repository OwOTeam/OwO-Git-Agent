import { useEffect, useState } from 'react';
import { api, toApiError } from '../api/client';
import { rehearsed } from '../api/forecast';
import type { RulesAfter } from '../api/branchRules';
import type { Outcome, Preview, Project, Strategy } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { laterPush } from '../lib/ruleWords';
import { useResource } from '../lib/useResource';
import { useSlow } from '../lib/useSlow';
import { useAction, useShell } from './shell';
import { useWriter } from './writer';

/** What a merge and a rebase of `source` would do, and carrying one out. */
export function useIntegration(project: Project, source: string, onDone: () => Promise<void>) {
  const { t, language } = useI18n();
  const { assist, notify } = useShell();
  const { busy, run } = useAction();
  const [autostash, setAutostash] = useState(false);
  const [explanation, setExplanation] = useState('');
  const writer = useWriter(`explanation:${project.id}:${source}`);
  // Nobody reads it once the plan is closed, and it would go on to cost something.
  const { stop } = writer;
  useEffect(() => stop, [stop]);
  const url = `/projects/${project.id}/integrate`;
  const preview = useResource(`${project.id}:${source}`, () => api.get<Preview>(url, { source }));
  const data = preview.data;
  const target = data?.branch ?? 'HEAD';
  const diverged = data !== undefined && ['merge', 'rebase'].includes(data.advice.strategy);
  // GitHub is asked separately, so that the preview is there at once.
  const asks = data !== undefined && data.advice.strategy !== 'nothing';
  const rules = useResource(asks ? `${project.id}:${source}:${data.seen}` : null, () =>
    api.get<RulesAfter | null>(`${url}/rules`, { source }),
  );
  const slow = useSlow(asks && rules.data === undefined && !rules.error);

  const start = (strategy: Strategy) =>
    run({ name: strategy, project, operation: t(strategy === 'rebase' ? 'integrate.onto' : 'integrate.into', { source }) }, async () => {
      const send = () => api.post<Outcome>(url, { source, strategy, autostash }, rehearsed(data!.seen));
      const { result } = await send().catch(async (reason) => {
        // What is on the screen is not what would happen now.
        if (toApiError(reason).code === 'git_state_changed') await preview.reload();
        throw reason;
      });
      await onDone();
      const done = result === 'done';
      notify({ tone: done ? 'ok' : 'attention', title: done ? t('integrate.done', { source, target }) : t('integrate.stopped') });
    });
  const explain = () =>
    run({ name: 'explain', project, operation: t('integrate.explain') }, async () => {
      await writer.start(async (show, signal) => {
        const text = await assist<string>(project, 'integration', { source, language }, show, signal);
        if (text) setExplanation(text);
      });
    });
  return {
    preview,
    data,
    target,
    /** Both sides have commits, so there is something to choose. */
    diverged,
    /** What GitHub will say when the result is pushed. */
    later: laterPush(t, { data: rules.data, failed: rules.error !== undefined, slow }, target, diverged),
    blocked: Boolean(data?.dirty) && !autostash,
    reason: data && t(`reason.${data.advice.reason}`, { source, target, count: data.published }),
    autostash,
    setAutostash,
    start,
    explain,
    explaining: writer.writing,
    stopExplaining: stop,
    explanation: writer.text || explanation,
    busy,
  };
}

/** Where a rebase would stop. What comes later depends on how it is resolved. */
export function stopText(preview: Preview, t: Translate): string | null {
  const stop = preview.rebase_stop;
  if (!stop) return null;
  const total = preview.rebase_steps;
  const text = t('integrate.rebase_stop', { step: stop.step, total, subject: stop.commit.subject });
  return stop.step < total ? `${text} ${t('integrate.rebase_later')}` : text;
}
