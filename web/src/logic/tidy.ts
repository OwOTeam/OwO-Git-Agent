import { useEffect, useState } from 'react';
import { api } from '../api/client';
import type { CommitDetail, Project, TidyStep, Unpublished } from '../api/types';
import { useI18n } from '../i18n';
import { moveItem } from '../lib/order';
import { useResource } from '../lib/useResource';
import { useGit } from './git';
import { useShell } from './shell';

export interface Row {
  commit: string;
  subject: string;
  action: TidyStep['action'];
  /** Set when the user gave the commit another message. */
  message: string | null;
}

/** A join needs a kept commit below it, even after reordering or dropping rows. */
export function joinRules(rows: Pick<Row, 'action'>[]) {
  const last = rows.findLastIndex((row) => row.action === 'keep');
  const canJoin = (at: number) => at < last;
  const nothingToJoin = rows.some((row, at) => row.action === 'join' && !canJoin(at));
  return { canJoin, nothingToJoin };
}

/** Commits that were not pushed yet: put in order, join, reword or drop. */
export function useTidy(project: Project, onDone: () => void) {
  const { t } = useI18n();
  const { ask } = useShell();
  const git = useGit(project);
  const list = useResource(project.id, () => api.get<Unpublished>(`/projects/${project.id}/tidy`));
  /** Newest first, as everywhere else. */
  const [rows, setRows] = useState<Row[]>([]);
  const start = () =>
    setRows(
      (list.data?.commits ?? [])
        .map(({ id, subject }) => ({ commit: id, subject, action: 'keep' as const, message: null }))
        .reverse(),
    );
  useEffect(start, [list.data]);

  const change = (commit: string, part: Partial<Row>) =>
    setRows((all) => all.map((row) => (row.commit === commit ? { ...row, ...part } : row)));
  const messageOf = async (commit: string) =>
    (await api.get<CommitDetail>(`/projects/${project.id}/commits/${commit}`)).message;
  const reword = async (row: Row) => {
    const answer = await ask({
      title: t('tidy.reword_title'),
      lines: [],
      input: { label: t('commit.message'), value: row.message ?? (await messageOf(row.commit)), lines: 8 },
      confirm: t('tidy.save_message'),
      easy: true,
    });
    if (answer) change(row.commit, { message: answer.text, subject: answer.text.split('\n')[0]! });
  };

  const { canJoin, nothingToJoin } = joinRules(rows);
  const original = [...(list.data?.commits ?? [])].reverse();
  const changed = rows.some(
    (row, at) => row.commit !== original[at]?.id || row.action !== 'keep' || row.message !== null,
  );
  const dropped = rows.filter((row) => row.action === 'drop');
  const save = async () => {
    if (!changed || nothingToJoin) return;
    const steps: TidyStep[] = rows.map(({ commit, action, message }) => ({ commit, action, message })).reverse();
    const body = { head: list.data!.head, steps };
    const saved = await git.carry(
      { does: 'tidy', ...body },
      {
        title: t('tidy.save_title'),
        lines: [t('tidy.save_text'), t('tidy.save_aside')],
        items: dropped.length ? dropped.map((row) => `${t('tidy.drop')}: ${row.subject}`) : undefined,
        confirm: t('tidy.apply'),
        danger: dropped.length > 0,
        easy: dropped.length === 0,
      },
      { path: 'tidy', body: { ...body, autostash: true }, done: t('tidy.saved') },
    );
    if (saved) onDone();
  };
  return {
    list,
    rows,
    canJoin,
    move: (from: number, to: number) => setRows((all) => moveItem(all, from, to)),
    setAction: (row: Row, action: Row['action']) => change(row.commit, { action }),
    reword,
    reset: start,
    problem: nothingToJoin ? t('tidy.nothing_to_join') : null,
    changed,
    canSave: changed && !nothingToJoin,
    save,
    busy: git.busy,
  };
}
