import { useEffect, useRef } from 'react';
import { api } from '../api/client';
import type { Agent, Card, RoutedTask, TaskSummary } from '../api/types';
import type { Desk } from '../api/desks';
import type { Translate } from '../i18n';
import { useChanged } from '../lib/changed';
import type { Lit } from '../lib/lamps';
import { sameContent, useResource } from '../lib/useResource';
import { AGENT_NAMES } from './agents';

/** The same label for the two task lists and both detail headers. */
export function taskLabel(task: RoutedTask & { agent: Agent }) {
  return task.route ? `${task.route.model} · ${task.provider_name || task.route.provider}` : AGENT_NAMES[task.agent];
}

export function taskCost(task: RoutedTask, t: Translate, money: (cost: number) => string) {
  if (!task.route) return '';
  if (task.payer === 'unknown') return t('usage.unknown');
  if (task.bill?.cost != null && task.bill.cost > 0) return money(task.bill.cost);
  if (task.payer === 'local' && (!task.bill || task.bill.cost === 0)) return t('task.payer_local');
  if (!task.bill?.requests || task.bill.incomplete || task.bill.cost == null) return t('usage.unknown');
  return money(task.bill.cost);
}

export const tasksWaiting = (tasks: readonly Pick<TaskSummary, 'state'>[] = []) =>
  tasks.filter(({ state }) => state === 'asking' || state === 'ready').length;

/** One list for the badge, tasks and the tasks linked from desks or cards. */
export function useTaskList(project: string, onBoard: boolean, lamp: Lit | undefined) {
  const path = `/projects/${project}/tasks`;
  const list = useResource(path, () => api.get<TaskSummary[]>(path), onBoard ? 3000 : 0, sameContent);
  const { reload } = list;
  useChanged(project, reload);
  const signal = lamp && [lamp.light, lamp.id, lamp.until, lamp.others].join();
  const before = useRef(signal);
  useEffect(() => {
    // Outside the board, follow news from the lamps the sidebar already reads.
    if (!onBoard && before.current !== signal && document.visibilityState === 'visible') void reload();
    before.current = signal;
  }, [onBoard, signal, reload]);
  useEffect(() => {
    if (onBoard) return;
    const show = () => {
      if (document.visibilityState === 'visible') void reload();
    };
    addEventListener('focus', show);
    document.addEventListener('visibilitychange', show);
    return () => {
      removeEventListener('focus', show);
      document.removeEventListener('visibilitychange', show);
    };
  }, [onBoard, reload]);
  return list;
}

export type TaskList = ReturnType<typeof useTaskList>;

export function taskDesks(tasks: ReadonlyMap<string, TaskSummary>, cards: readonly Card[], desks: readonly Desk[], since: string) {
  const links = new Map<string, TaskSummary>();
  for (const card of cards) {
    for (const worker of card.workers) {
      const task = worker.task ? tasks.get(worker.task) : undefined;
      if (worker.talk && task?.route && task.agent === worker.agent) links.set(`${worker.agent}:${worker.talk}`, task);
    }
  }
  const byDesk = new Map<string, TaskSummary>();
  for (const desk of desks) {
    const task = [desk.id, ...desk.before].map((id) => links.get(`${desk.agent}:${id}`)).find(Boolean);
    if (task) byDesk.set(desk.id, task);
  }
  const seated = new Set([...byDesk.values()].map(({ id }) => id));
  // Isolated client sessions may have no desk record in the project.
  const unseated = [...tasks.values()].filter((task) => task.route && !seated.has(task.id) &&
    (task.state === 'working' || task.state === 'asking' || Date.parse(task.updated_at) >= Date.parse(since)));
  return { byDesk, unseated };
}
