import { ArrowLeft, ArrowRight, Plus } from 'lucide-react';
import { useState } from 'react';
import type { RulesPreview, RuleWarning } from '../../api/branchRules';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { branchNames, ruleTable } from '../../lib/ruleTable';
import { ruleWords } from '../../lib/ruleWords';
import { MOST_APPROVALS, useRuleChange, type RuleChange, type RuleJob } from '../../logic/ruleChange';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import './ruleTable.css';

interface Props {
  project: Project;
  branch: string;
  job: RuleJob;
  onClose: () => void;
  onDone: () => Promise<void>;
  onNext: (job: RuleJob) => void;
}

/** Makes, changes, switches off or deletes a ruleset. It counts for everybody, so both states are shown first. */
export function RuleWindow(props: Props) {
  const { t } = useI18n();
  const { Button, Loading, Problem, Window, names } = useKit();
  const { branch, job, onClose } = props;
  const state = useRuleChange(props);
  const { form, preview, compares, draft, missing } = state;
  const takes = job.does === 'delete';
  const step = job.does === 'switch' ? (job.on ? 'on' : 'off') : job.does;
  const ready = preview.data && !preview.data.nothing;
  return (
    <Window
      key={compares ? 'compare' : 'fill'}
      title={t(`rule_change.title_${step}`, { branch, name: preview.data?.name ?? draft?.name ?? '' })}
      stays={compares}
      onClose={onClose}
      footer={
        compares ? (
          <>
            {state.fills ? (
              <Button icon={ArrowLeft} onClick={state.back}>
                {t('common.back')}
              </Button>
            ) : (
              <span data-focus={takes || undefined} className={names.row}>
                <Button onClick={onClose}>{t('common.cancel')}</Button>
              </span>
            )}
            {ready && (
              <Button kind={takes ? 'remove' : 'primary'} busy={state.saving} onClick={() => void state.save()}>
                {t(`rule_change.go_${step}`)}
              </Button>
            )}
          </>
        ) : (
          <>
            <Button onClick={onClose}>{t('common.cancel')}</Button>
            <Button kind="primary" icon={ArrowRight} disabled={!draft || missing !== null} onClick={state.compare}>
              {t('rule_change.next')}
            </Button>
          </>
        )
      }
    >
      {compares ? (
        <>
          {preview.error && <Problem error={preview.error} onRetry={preview.reload} />}
          {preview.loading && <Loading label={t('rule_change.comparing')} />}
          {preview.data && <Comparison preview={preview.data} branch={branch} takes={takes} />}
        </>
      ) : (
        <>
          {form.error && <Problem error={form.error} onRetry={form.reload} />}
          {form.loading && <Loading />}
          {draft && <Fill state={state} />}
        </>
      )}
    </Window>
  );
}

function Fill({ state }: { state: RuleChange }) {
  const { t } = useI18n();
  const { Field, names } = useKit();
  const { draft, change, wish, form, missing } = state;
  const bare = missing === 'nothing' || missing === 'nothing_left';
  const { name, wish: asked, admins } = draft!;
  const { others, more_exceptions, branches } = form.data!;
  const tick = (label: string, checked: boolean, onChange: (on: boolean) => void, hint?: string) => (
    <label className={names.check}>
      <input type="checkbox" checked={checked} onChange={(event) => onChange(event.target.checked)} />
      <span>
        {label}
        {hint && <span className={`${names.muted} rule-pick`}>{hint}</span>}
      </span>
    </label>
  );
  return (
    <div className={names.stack}>
      <p className={names.muted}>{t('rule_change.for_branches', { branches: branchNames(t, branches) })}</p>
      <Field label={t('rule_change.name')} hint={missing && !bare ? t(`rule_change.${missing}`) : undefined}>
        <input className={names.input} value={name} maxLength={100} onChange={(event) => change({ name: event.target.value })} />
      </Field>
      <fieldset className="rule-pick">
        <legend>{t('rule_change.rules')}</legend>
        {tick(t('rule_change.pick_force_push'), asked.no_force_push, (on) => wish({ no_force_push: on }), t('rule_change.pick_force_push_hint'))}
        {tick(t('rule_change.pick_delete'), asked.no_deletion, (on) => wish({ no_deletion: on }))}
        {tick(t('rule_change.pick_pull'), asked.pull_request, (on) => wish(on ? { pull_request: true } : { pull_request: false, approvals: 0, conversations: false }), t('rule_change.pick_pull_hint'))}
        <Unfold>
          {asked.pull_request && (
            <div className="rule-pick__more">
              <Field label={t('rule_change.pick_approvals')}>
                <select className={`${names.input} rule-pick__number`} value={asked.approvals} onChange={(event) => wish({ approvals: Number(event.target.value) })}>
                  {Array.from({ length: MOST_APPROVALS + 1 }, (_, count) => (
                    <option key={count}>{count}</option>
                  ))}
                </select>
              </Field>
              {tick(t('rule_change.pick_conversations'), asked.conversations, (on) => wish({ conversations: on }))}
            </div>
          )}
        </Unfold>
        {tick(t('rule_change.pick_signatures'), asked.signatures, (on) => wish({ signatures: on }), t('rule_change.pick_signatures_hint'))}
        {tick(t('rule_change.pick_merge_commits'), asked.no_merge_commits, (on) => wish({ no_merge_commits: on }))}
      </fieldset>
      <Checks chosen={asked.checks} known={form.data!.checks} onChange={(checks) => wish({ checks })} />
      <fieldset className="rule-pick">
        <legend>{t('rule_change.exceptions')}</legend>
        {tick(t('rule_change.pick_admins'), admins, (on) => change({ admins: on }), t('rule_change.pick_admins_hint'))}
        {more_exceptions > 0 && <p className={names.muted}>{t('rule_change.more_exceptions', { count: more_exceptions })}</p>}
      </fieldset>
      {others.length > 0 && <p className={names.muted}>{t('rule_change.others_stay', { rules: others.map((rule) => ruleWords(t, rule).text).join(t('branch_rule.between')) })}</p>}
      {bare && <p className={names.muted}>{t(`rule_change.${missing}`)}</p>}
    </div>
  );
}

/** Names come from what has run lately. One wrong letter, and nobody can merge any more. */
function Checks({ chosen, known, onChange }: { chosen: string[]; known: string[] | null; onChange: (checks: string[]) => void }) {
  const { t } = useI18n();
  const { Button, Field, names } = useKit();
  const [own, setOwn] = useState('');
  const all = [...new Set([...chosen, ...(known ?? [])])].sort();
  const add = () => {
    const name = own.trim();
    if (name && !chosen.includes(name)) onChange([...chosen, name].sort());
    setOwn('');
  };
  return (
    <fieldset className="rule-pick">
      <legend>{t('rule_change.checks_title')}</legend>
      <p className={names.muted}>{t(known === null ? 'rule_change.checks_unknown' : known.length ? 'rule_change.checks_hint' : 'rule_change.checks_none')}</p>
      {all.map((name) => (
        <label key={name} className={names.check}>
          <input
            type="checkbox"
            checked={chosen.includes(name)}
            onChange={(event) => onChange(event.target.checked ? [...chosen, name].sort() : chosen.filter((one) => one !== name))}
          />
          <span>{name}</span>
        </label>
      ))}
      <Field label={t('rule_change.checks_other')}>
        <span className="rule-pick__add">
          <input
            className={names.input}
            value={own}
            onChange={(event) => setOwn(event.target.value)}
            onKeyDown={(event) => {
              if (event.key !== 'Enter') return;
              event.preventDefault();
              add();
            }}
          />
          <Button icon={Plus} disabled={!own.trim()} onClick={add}>
            {t('rule_change.checks_add')}
          </Button>
        </span>
      </Field>
    </fieldset>
  );
}

function Comparison({ preview, branch, takes }: { preview: RulesPreview; branch: string; takes: boolean }) {
  const { t } = useI18n();
  const { Note, names } = useKit();
  const { branches, except, others, more_exceptions, after, warnings, nothing } = preview;
  if (nothing) return <p>{t('rule_change.no_change')}</p>;
  const words = others.map((rule) => ruleWords(t, rule).text).join(t('branch_rule.between'));
  const only = branches.length === 1 && branches[0] === `refs/heads/${branch}`;
  return (
    <div className={names.stack}>
      {/* Can be reached with the keyboard, or nobody could scroll here without a mouse. */}
      <div className="rule-table" role="table" tabIndex={0} aria-label={t('rule_change.table', { branch })}>
        <div role="row">
          <span role="columnheader">{branch}</span>
          <span role="columnheader">{t('rule_change.now')}</span>
          <span role="columnheader">{t('rule_change.then')}</span>
        </div>
        {ruleTable(t, preview).map(({ what, before, after: then, changed }) => (
          <div key={what} role="row" data-changed={changed || undefined}>
            <span role="rowheader">{what}</span>
            <span role="cell">{before}</span>
            <span role="cell">
              {changed && <ArrowRight size={14} role="img" aria-label={t('rule_change.changed')} />}
              {then}
            </span>
          </div>
        ))}
      </div>
      <p>
        <strong>{t('rule_change.whom')}</strong> {t(after.on && after.admins ? 'rule_change.whom_but_admins' : 'rule_change.whom_all')}
      </p>
      {!only && <p>{t('rule_change.also_for', { branches: branchNames(t, branches) })}{except.length > 0 && ` ${t('rule_change.not_for', { branches: branchNames(t, except) })}`}</p>}
      {words && <p className={names.muted}>{t(takes ? 'rule_change.others_go' : 'rule_change.others_stay', { rules: words })}</p>}
      {more_exceptions > 0 && !takes && <p className={names.muted}>{t('rule_change.more_exceptions', { count: more_exceptions })}</p>}
      {warnings.map((warning) => (
        <Note key={warning.kind}>
          <Caution warning={warning} />
        </Note>
      ))}
      {takes && <p className={names.muted}>{t('rule_change.delete_kept')}</p>}
    </div>
  );
}

function Caution({ warning }: { warning: RuleWarning }) {
  const { t } = useI18n();
  switch (warning.kind) {
    case 'alone':
      return t('rule_change.warn_alone', { count: warning.approvals });
    case 'never_ran':
      return t('rule_change.warn_never_ran', { names: warning.names.join(', ') });
    default:
      return t(`rule_change.warn_${warning.kind}`);
  }
}
