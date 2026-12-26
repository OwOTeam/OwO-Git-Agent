import { Pencil, Power, RotateCcw, Shield, ShieldPlus, Trash2 } from 'lucide-react';
import { useState } from 'react';
import type { BranchRules, KeptRules, RestingRuleSet, RuleSet } from '../../api/branchRules';
import { useI18n } from '../../i18n';
import { commonException, ruleWords } from '../../lib/ruleWords';
import { isFree, useBranchRules } from '../../logic/branchRules';
import type { RuleJob } from '../../logic/ruleChange';
import { useKit } from '../../parts/kit';
import { GitHubLink, OutLink } from '../../parts/OutLink';
import type { SectionProps } from './GitHubView';
import { ProtectedMark } from './ProtectedMark';
import { RuleWindow } from './RuleWindow';

/** What GitHub demands of each branch. Who manages the repository can change it. */
export function Rules({ head, ...hub }: SectionProps) {
  const { t } = useI18n();
  const { Empty, Loading, Panes, Problem, Row, Rows, names, useShowRight } = useKit();
  const showRight = useShowRight();
  const state = useBranchRules(hub);
  const { rules, chosen } = state;
  const [job, setJob] = useState<RuleJob | null>(null);
  return (
    <>
      <Panes
        head={head}
        rightKey={chosen}
        rightLabel={chosen}
        left={
          <>
            {state.searchable && (
              <input
                className={names.input}
                type="search"
                value={state.filter}
                placeholder={t('branch_rule.filter')}
                aria-label={t('branch_rule.filter')}
                onChange={(event) => state.setFilter(event.target.value)}
              />
            )}
            {state.unknown && <p className={names.muted}>{t('branch_rule.list_unknown')}</p>}
            {state.shown.length > 0 ? (
              <Rows label={t('branch_rule.branches')}>
                {state.shown.map((name) => (
                  <Row
                    key={name}
                    current={name === chosen}
                    title={name}
                    marks={state.isProtected(name) && <ProtectedMark name={name} />}
                    onOpen={() => {
                      state.choose(name);
                      showRight();
                    }}
                  />
                ))}
              </Rows>
            ) : (
              <p className={names.muted}>{t('branch_rule.no_hits')}</p>
            )}
            {state.more && <p className={names.muted}>{t('branch_rule.more')}</p>}
          </>
        }
        right={
          <>
            {rules.error?.code === 'branch_rules_plan' ? (
              <Empty icon={Shield} title={t('error.branch_rules_plan')} />
            ) : (
              rules.error && <Problem error={rules.error} onRetry={state.reload} />
            )}
            {rules.loading && <Loading />}
            {rules.data && <RulesOfBranch rules={rules.data} isDefault={rules.data.branch === hub.repository.default_branch} onJob={setJob} />}
          </>
        }
      />
      {job && <RuleWindow key={JSON.stringify(job)} project={hub.project} branch={chosen} job={job} onClose={() => setJob(null)} onDone={state.reload} onNext={setJob} />}
    </>
  );
}

interface OfBranch {
  rules: BranchRules;
  isDefault: boolean;
  onJob: (job: RuleJob) => void;
}

function RulesOfBranch({ rules, isDefault, onJob }: OfBranch) {
  const { t } = useI18n();
  const { Button, Card, Note, names } = useKit();
  const { branch, sets, older, resting, repeated, removed, manages, pages } = rules;
  const groups = sets.length + (older.sight === 'none' ? 0 : 1);
  return (
    <>
      <div className="hub-line">
        <h2 data-copyable>{branch}</h2>
        <GitHubLink href={pages.rulesets} label={t('hub.open_page')} />
      </div>
      {isFree(rules) ? (
        <Card title={t('branch_rule.free_title')}>
          <div className={names.stack}>
            <p>{t(isDefault ? 'branch_rule.free_default' : 'branch_rule.free', { branch })}</p>
            <p>
              {manages ? (
                <Button kind="primary" icon={ShieldPlus} onClick={() => onJob({ does: 'create' })}>
                  {t('rule_change.protect')}
                </Button>
              ) : (
                <span className={names.muted}>{t('branch_rule.by_repository')}</span>
              )}
            </p>
          </div>
        </Card>
      ) : (
        (sets.length > 0 || older.set) && (
          <p>{t(groups > 1 ? 'branch_rule.applies_both' : 'branch_rule.applies', { branch })}</p>
        )
      )}
      {older.sight === 'hidden' && <Note>{t(sets.length ? 'branch_rule.hidden_more' : 'branch_rule.hidden')}</Note>}
      {sets.map((set, at) => (
        <Group key={at} set={set} manages={manages} onJob={onJob} />
      ))}
      {older.set && <Group set={older.set} manages={manages} part={older.sight === 'part'} repeated={repeated.map((demand) => ruleWords(t, demand).text)} onJob={onJob} />}
      {!isFree(rules) && manages && (
        <p>
          <Button icon={ShieldPlus} onClick={() => onJob({ does: 'create' })}>
            {t('rule_change.protect_more')}
          </Button>
        </p>
      )}
      {resting.length > 0 && <Resting sets={resting} manages={manages} onJob={onJob} />}
      {removed.length > 0 && <Removed sets={removed} onJob={onJob} />}
    </>
  );
}

interface GroupProps {
  set: RuleSet;
  manages: boolean;
  part?: boolean;
  /** What a ruleset demands as well. Only for the older protection. */
  repeated?: string[];
  onJob: (job: RuleJob) => void;
}

/** One ruleset, or the older protection: what it demands, of whom, and who can change it. */
function Group({ set, manages, part = false, repeated = [], onJob }: GroupProps) {
  const { t } = useI18n();
  const { Button, Card, Tag, names } = useKit();
  const { id, origin, owner, name, page } = set;
  const common = commonException(set.rules);
  const own = origin === 'repository' || origin === 'older';
  const removal = origin === 'repository' && manages && id !== null && (
    <Button kind="remove" icon={Trash2} onClick={() => onJob({ does: 'delete', set: id })}>
      {t('rule_change.delete')}
    </Button>
  );
  return (
    <Card title={origin === 'older' ? t('branch_rule.older') : name} mark={removal}>
      <div className={names.stack}>
        <p className={names.muted}>{t(`branch_rule.from_${origin}`, { owner, name })}</p>
        <ul className="steps" data-copyable>
          {set.rules.map((rule, at) => {
            const { text, more } = ruleWords(t, rule);
            return (
              <li key={at}>
                <div>
                  {text}
                  {more.map((line) => (
                    <p key={line} className={names.muted}>
                      {line}
                    </p>
                  ))}
                </div>
                {common === null && <Tag>{t(`branch_rule.tag_${rule.exception}`)}</Tag>}
              </li>
            );
          })}
        </ul>
        {part && <p className={names.muted}>{t('branch_rule.part')}</p>}
        {common !== null && common !== 'never' && <p>{t(`branch_rule.except_${common}`)}</p>}
        {repeated.length > 0 && <p>{t('rule_change.repeated', { rules: repeated.join(t('branch_rule.between')) })}</p>}
        {origin === 'older' && manages && <p className={names.muted}>{t('rule_change.older_hint')}</p>}
        {origin === 'repository' && manages && id !== null && (
          <div className={names.row}>
            <Button icon={Pencil} onClick={() => onJob({ does: 'change', set: id })}>
              {t('rule_change.change')}
            </Button>
            <Button icon={Power} onClick={() => onJob({ does: 'switch', set: id, on: false })}>
              {t('rule_change.go_off')}
            </Button>
          </div>
        )}
        <p className="hub-by">
          {own && manages ? (
            <OutLink href={page}>{t(origin === 'older' ? 'rule_change.convert' : 'branch_rule.change')}</OutLink>
          ) : (
            <>
              <span className={names.muted}>{t(`branch_rule.by_${own ? 'repository' : origin}`, { owner })}</span>
              {/* Settings can only be opened by those who may change them. */}
              {origin !== 'older' && <OutLink href={page}>{t('branch_rule.see')}</OutLink>}
            </>
          )}
        </p>
      </div>
    </Card>
  );
}

function Resting({ sets, manages, onJob }: { sets: RestingRuleSet[]; manages: boolean; onJob: (job: RuleJob) => void }) {
  const { t } = useI18n();
  const { Button, Card, Tag, names } = useKit();
  return (
    <Card title={t('branch_rule.resting')}>
      <div className={names.stack}>
        <p className={names.muted}>{t('branch_rule.resting_hint')}</p>
        <ul className="steps">
          {sets.map((set, at) => (
            <li key={at}>
              <OutLink href={set.page}>{set.name}</OutLink>
              <span className={names.row}>
                <Tag tone="over">{t(`branch_rule.rest_${set.rest}`)}</Tag>
                {manages && set.origin === 'repository' && (
                  <Button icon={Power} label={t('rule_change.turn_on_name', { name: set.name })} onClick={() => onJob({ does: 'switch', set: set.id, on: true })}>
                    {t('rule_change.go_on')}
                  </Button>
                )}
              </span>
            </li>
          ))}
        </ul>
      </div>
    </Card>
  );
}

/** Deleted in this program. GitHub gives it a new number when it is made again. */
function Removed({ sets, onJob }: { sets: KeptRules[]; onJob: (job: RuleJob) => void }) {
  const { t, ago } = useI18n();
  const { Button, Card, names } = useKit();
  return (
    <Card title={t('rule_change.removed')}>
      <ul className="steps">
        {sets.map(({ key, name, at }) => (
          <li key={key}>
            <span>
              {name} <span className={names.muted}>{ago(at)}</span>
            </span>
            <Button icon={RotateCcw} label={t('rule_change.restore_name', { name })} onClick={() => onJob({ does: 'restore', kept: key })}>
              {t('rule_change.restore')}
            </Button>
          </li>
        ))}
      </ul>
    </Card>
  );
}
