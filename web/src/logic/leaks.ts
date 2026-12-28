import { useEffect, useState } from 'react';
import { api } from '../api/client';
import type { Leak, LeakAnswer, LeaksView, Protection } from '../api/leaks';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { announce, useChanged } from '../lib/changed';
import { groupOf } from '../lib/leaks';
import { sameContent, useResource } from '../lib/useResource';
import { useCopy } from './copy';
import { useAction, useShell } from './shell';
import { useTools } from './tools';

const at = (project: Project) => `/projects/${project.id}/leaks`;
const EVERY = 1_500;

const save = (project: Project, leak: Leak, answer: LeakAnswer) =>
  api.put(`${at(project)}/${encodeURIComponent(leak.id)}`, { answer });

/** What a leak is called: by its service, or by its kind. */
export function useLeakName() {
  const { t } = useI18n();
  return ({ kind, service }: Leak) => (service ? t('secrets.kind_service', { service }) : t(`secrets.kind_${kind}`));
}

/** The secrets in the history of a project, and what became of them. */
export function useLeaks(project: Project) {
  const { t } = useI18n();
  const { notify, fail } = useShell();
  const { busy, run } = useAction();
  const [looking, setLooking] = useState(true);
  const view = useResource(at(project), () => api.get<LeaksView>(at(project)), looking ? EVERY : 0, sameContent);
  const { data, reload } = view;
  useChanged(project.id, reload);

  // Whoever opens this wants to know how it is now. Only what is new is read.
  const [asked, setAsked] = useState(false);
  const { id } = project;
  useEffect(() => {
    const ask = async () => {
      // Without an answer, the list still shows what is known.
      await api.post(`/projects/${id}/leaks/check`).catch(() => undefined);
      setAsked(true);
      await reload();
    };
    void ask();
  }, [id, reload]);
  const running = !asked || Boolean(data?.busy);
  useEffect(() => {
    setLooking(running);
    // Done: the list of projects may have a new mark.
    if (!running) void announce(id);
  }, [running, id]);

  const actions = { open: 'leaks.open_again', later: 'leaks.later', replaced: 'leaks.mark_replaced', not_secret: 'leaks.mark_not_secret' };
  const answer = (leak: Leak, given: LeakAnswer) =>
    run({ name: leak.id, project, operation: t(actions[given]) }, async () => {
      const before = leak.answer;
      await save(project, leak, given);
      await announce(id);
      if (given === 'open') return;
      const undo = async () => {
        await save(project, leak, before);
        await announce(id);
      };
      notify({
        tone: 'ok',
        title: t(`leaks.saved_${given}`),
        action: { label: t('common.undo'), run: () => void undo().catch((error) => fail(error, undefined, { project: project.name, operation: t('common.undo') })) },
      });
    });
  const again = () =>
    run({ name: 'check', project, operation: t('leaks.again') }, async () => {
      await api.post(`${at(project)}/check`);
      setLooking(true);
      await reload();
    });
  return { view, running, busy, answer, again };
}

/** Text for whoever has to replace it. It says where, and never what. */
export function useLeakNote(project: Project) {
  const { t, dateTime } = useI18n();
  const nameOf = useLeakName();
  const copy = useCopy();
  return (leak: Leak) => {
    const places = leak.places.map(({ path, line, commit, date }) => {
      const parts = [path, line !== null && t('secrets.line', { number: line }), commit.slice(0, 8), date && dateTime(date)];
      return `- ${parts.filter(Boolean).join(' · ')}`;
    });
    if (leak.more_places) places.push(`- ${t('leaks.more_places', { count: leak.more_places })}`);
    const lines = [
      `${project.name}: ${nameOf(leak)}${leak.hint ? ` (${leak.hint})` : ''}`,
      t(`leaks.reach_${leak.reach}`),
      ...places,
      '',
      ...(['replace', 'used', 'settings'] as const).map((step, index) => `${index + 1}. ${t(`leaks.step_${step}`)}`),
      ...(leak.page ? ['', leak.page] : []),
    ];
    return copy(lines.join('\n'), t('leaks.copied'));
  };
}

/** What GitHub itself does. Missing if the project is not there. */
export function useProtection(project: Project) {
  const path = `/projects/${project.id}/github/protection`;
  return useResource(path, () => api.get<Protection | null>(path));
}

/** The red line above a project with secrets that were pushed. */
export function useLeakBar(project: Project) {
  const { t } = useI18n();
  const tools = useTools();
  const { busy, run } = useAction();
  return {
    open: () => tools.open({ kind: 'leaks', project }),
    busy: busy === 'later',
    /** Until tomorrow. The mark in the list of projects stays. */
    later: () =>
      run({ name: 'later', project, operation: t('leaks.later') }, async () => {
        const { leaks } = await api.get<LeaksView>(at(project));
        const urgent = leaks.filter((leak) => groupOf(leak) === 'urgent' && leak.answer === 'open');
        for (const leak of urgent) await save(project, leak, 'later');
        await announce(project.id);
      }),
  };
}

export function useCheckAll() {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const start = () =>
    run('check', async () => {
      await api.post('/leaks/check');
      notify({ tone: 'info', title: t('leaks.all_started') });
    });
  return { busy: busy === 'check', start };
}
