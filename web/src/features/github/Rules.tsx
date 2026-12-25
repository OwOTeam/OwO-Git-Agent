import { Shield } from 'lucide-react';
import type { BranchRules, RestingRuleSet, RuleSet } from '../../api/branchRules';
import { useI18n } from '../../i18n';
import { commonException, ruleWords } from '../../lib/ruleWords';
import { isFree, useBranchRules } from '../../logic/branchRules';
import { useKit } from '../../parts/kit';
import { GitHubLink, OutLink } from '../../parts/OutLink';
import type { SectionProps } from './GitHubView';
import { ProtectedMark } from './ProtectedMark';

/** What GitHub demands of each branch. It can only be read here. */
export function Rules({ head, ...hub }: SectionProps) {
  const { t } = useI18n();
  const { Empty, Loading, Panes, Problem, Row, Rows, names, useShowRight } = useKit();
  const showRight = useShowRight();
  const state = useBranchRules(hub);
  const { rules, chosen } = state;
  return (
    <Panes
      rightKey={chosen}
      rightLabel={chosen}
      left={
        <>
          {head}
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
          {rules.data && <RulesOfBranch rules={rules.data} isDefault={rules.data.branch === hub.repository.default_branch} />}
        </>
      }
    />
  );
}

function RulesOfBranch({ rules, isDefault }: { rules: BranchRules; isDefault: boolean }) {
  const { t } = useI18n();
  const { Card, Note, names } = useKit();
  const { branch, sets, older, resting, manages, pages } = rules;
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
                <OutLink href={pages.rulesets}>{t('branch_rule.add')}</OutLink>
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
        <Group key={at} set={set} manages={manages} />
      ))}
      {older.set && <Group set={older.set} manages={manages} part={older.sight === 'part'} />}
      {resting.length > 0 && <Resting sets={resting} />}
    </>
  );
}

/** One ruleset, or the older protection: what it demands, of whom, and who can change it. */
function Group({ set, manages, part = false }: { set: RuleSet; manages: boolean; part?: boolean }) {
  const { t } = useI18n();
  const { Card, Tag, names } = useKit();
  const { origin, owner, name, page } = set;
  const common = commonException(set.rules);
  const own = origin === 'repository' || origin === 'older';
  return (
    <Card title={origin === 'older' ? t('branch_rule.older') : name}>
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
        <p className="hub-by">
          {own && manages ? (
            <OutLink href={page}>{t('branch_rule.change')}</OutLink>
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

function Resting({ sets }: { sets: RestingRuleSet[] }) {
  const { t } = useI18n();
  const { Card, Tag, names } = useKit();
  return (
    <Card title={t('branch_rule.resting')}>
      <div className={names.stack}>
        <p className={names.muted}>{t('branch_rule.resting_hint')}</p>
        <ul className="steps">
          {sets.map((set, at) => (
            <li key={at}>
              <OutLink href={set.page}>{set.name}</OutLink>
              <Tag tone="over">{t(`branch_rule.rest_${set.rest}`)}</Tag>
            </li>
          ))}
        </ul>
      </div>
    </Card>
  );
}
