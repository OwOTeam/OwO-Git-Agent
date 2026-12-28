import { useState } from 'react';
import type { RulesDone, RulesForm, RulesPlan, RulesPreview, RuleWish } from '../api/branchRules';
import { api, toApiError } from '../api/client';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

/** What somebody wants to do with a ruleset. The first two begin with a form, the others with the comparison. */
export type RuleJob =
  | { does: 'create' }
  | { does: 'change'; set: number }
  | { does: 'switch'; set: number; on: boolean }
  | { does: 'delete'; set: number }
  | { does: 'restore'; kept: string };

interface Draft {
  name: string;
  wish: RuleWish;
  admins: boolean;
}

/** GitHub takes no more. */
export const MOST_APPROVALS = 10;

const freeName = (name: string, taken: string[]) => {
  let free = name;
  for (let number = 2; taken.includes(free); number++) free = `${name} ${number}`;
  return free;
};

const asksNothing = (wish: RuleWish) =>
  !(wish.no_force_push || wish.no_deletion || wish.pull_request || wish.signatures || wish.no_merge_commits || wish.checks.length);

interface Wanted {
  project: Project;
  branch: string;
  job: RuleJob;
  onClose: () => void;
  /** Something is different on GitHub. */
  onDone: () => Promise<void>;
  /** Opens another one, for example to put back what was deleted. */
  onNext: (job: RuleJob) => void;
}

/** First the form, then both states side by side. Only after that something is sent. */
export function useRuleChange({ project, branch, job, onClose, onDone, onNext }: Wanted) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/github/branch-rules`;
  const set = job.does === 'change' ? job.set : undefined;
  const fills = job.does === 'create' || job.does === 'change';
  const form = useResource(fills ? `${project.id}:${branch}:${set}` : null, () => api.get<RulesForm>(`${base}/form`, { branch, set }));
  const [changed, setChanged] = useState<Draft | null>(null);
  const [compares, setCompares] = useState(!fills);
  /** Counts how often somebody else was faster. */
  const [round, setRound] = useState(0);
  const start: Draft | null = form.data && {
    name: form.data.name || freeName(t('rule_change.new_name', { branch }), form.data.names),
    wish: form.data.wish,
    admins: form.data.admins,
  } || null;
  const draft = changed ?? start;
  const plan: RulesPlan | null = !fills ? job : draft && (job.does === 'create' ? { does: 'create', ...draft } : { does: 'change', set: set!, ...draft });
  const preview = useResource(compares && plan ? JSON.stringify([project.id, branch, plan, round]) : null, () =>
    api.post<RulesPreview>(`${base}/preview`, { branch, plan }),
  );
  const change = (more: Partial<Draft>) => draft && setChanged({ ...draft, ...more });
  const wish = (more: Partial<RuleWish>) => draft && change({ wish: { ...draft.wish, ...more } });
  const taken = draft !== null && (form.data?.names ?? []).includes(draft.name.trim());
  // Saving a ruleset without rules would end the protection without saying so.
  const bare = draft !== null && asksNothing(draft.wish) && !form.data?.others.length;
  const step = job.does === 'switch' ? (job.on ? 'on' : 'off') : job.does;
  const save = () =>
    run({ name: 'save', project, operation: t(`rule_change.go_${step}`) }, async () => {
      let done: RulesDone;
      try {
        done = await api.post<RulesDone>(`${base}/change`, { branch, plan, seen: preview.data!.seen });
      } catch (reason) {
        if (toApiError(reason).code !== 'branch_rules_changed') throw reason;
        notify({ tone: 'attention', title: t('rule_change.changed_meanwhile') });
        setRound(round + 1);
        return;
      }
      const { name } = preview.data!;
      const back = done.kept && { label: t(plan!.does === 'delete' ? 'rule_change.restore' : 'rule_change.back'), run: () => onNext({ does: 'restore', kept: done.kept! }) };
      if (!done.as_shown) notify({ tone: 'attention', title: t('rule_change.other_than_shown', { name }), action: back || undefined });
      else if (!done.works) notify({ tone: 'attention', title: t('rule_change.not_at_work', { name, branch }) });
      else notify({
        tone: 'ok',
        replace: job.does === 'switch' ? `rule:${project.id}:${job.set}` : undefined,
        title: t(`rule_change.done_${step}`, { name }),
        action: (job.does === 'delete' && back) || undefined,
      });
      onClose();
      await onDone();
    });
  return {
    fills,
    form,
    draft,
    change,
    wish,
    /** Why one cannot go on. */
    missing: !draft ? null : !draft.name.trim() ? 'no_name' : taken ? 'name_taken' : bare ? (job.does === 'create' ? 'nothing' : 'nothing_left') : null,
    preview,
    compares,
    compare: () => setCompares(true),
    /** Back to the form, with everything that was filled in. */
    back: () => setCompares(false),
    save,
    saving: busy === 'save',
  };
}

export type RuleChange = ReturnType<typeof useRuleChange>;
