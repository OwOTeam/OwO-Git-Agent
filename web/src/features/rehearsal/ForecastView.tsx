import { ArrowRight, GitBranch, GitBranchPlus, Globe, Lock } from 'lucide-react';
import type { RulesAhead } from '../../api/branchRules';
import type { Forecast, Target } from '../../api/forecast';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import type { Question } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { Obstacles } from './Obstacles';
import { Facts, hasPictures, Pictures } from './Pictures';

interface Props {
  forecast: Forecast;
  project?: Project;
  stashAction?: Question['stashAction'];
  detour?: Question['detour'];
}

/** What the user's own operation will do, as part of the question about it. */
export function ForecastView({ forecast, project, detour, stashAction }: Props) {
  const { rehearsal, to } = forecast;
  return (
    <div className="rehearsal">
      {to.map((target) => (
        <Goal key={target.url} to={target} detour={detour} />
      ))}
      {rehearsal && <Facts rehearsal={rehearsal} project={project} stashAction={stashAction} quiet />}
      {hasPictures(rehearsal) && <Pictures rehearsal={rehearsal!} live />}
    </div>
  );
}

/** Where it goes, who can see it there, and what GitHub will say to it. */
function Goal({ to, detour }: { to: Target; detour?: Question['detour'] }) {
  const { t } = useI18n();
  const { Note, names } = useKit();
  const { branches, url, github, rules } = to;
  const words = ['rehearse.to', 'rehearse.to_branch'][branches.length] ?? 'rehearse.to_branches';
  // One question to GitHub without an answer is enough to read about.
  const silent = rules.some(({ told }) => told === 'nothing');
  const nobodyKnows = github && to.public === null;
  return (
    <>
      <p className="rehearsal__goal">
        <ArrowRight size={16} aria-hidden />
        <span>{t(words, { url, branch: branches[0] ?? '', branches: branches.join(', ') })}</span>
      </p>
      {github && to.public && (
        <p className="rehearsal__alarm">
          <Globe size={16} aria-hidden /> {t('rehearse.public')}
        </p>
      )}
      {github && to.public === false && (
        <p className={`rehearsal__goal ${names.muted}`}>
          <Lock size={16} aria-hidden /> <span>{t('rehearse.private')}</span>
        </p>
      )}
      {nobodyKnows && <Note>{t(silent ? 'rehearse.github_unknown' : 'rehearse.visibility_unknown')}</Note>}
      {rules.map((ahead) => (
        <Ahead key={ahead.branch} rules={ahead} named={rules.length > 1} detour={detour} />
      ))}
      {silent && !nobodyKnows && <Note>{t('rule_ahead.unknown')}</Note>}
    </>
  );
}

/** What the rules of one branch on GitHub will say to it. Nothing is held back because of them. */
function Ahead({ rules, named, detour }: { rules: RulesAhead; named: boolean; detour?: Question['detour'] }) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const { branch, told, obstacles } = rules;
  const passes = told === 'all' && obstacles.every((obstacle) => obstacle.verdict === 'excepted');
  // Nobody can tell whether an unknown exception helps, so the way around it is offered as well.
  const wantsPull = obstacles.find(
    ({ verdict, rule }) =>
      rule.kind === 'pull_request' && (verdict === 'blocked' || (verdict === 'maybe' && rule.exception === 'unknown')),
  );
  return (
    <>
      {named && branch && obstacles.length > 0 && (
        <p className="rehearsal__goal">
          <GitBranch size={16} aria-hidden /> <span data-copyable>{branch}</span>
        </p>
      )}
      <Obstacles
        obstacles={obstacles}
        title={(verdict) => t(verdict === 'excepted' && passes ? 'rule_ahead.excepted_passes' : `rule_ahead.${verdict}`)}
        advice={(verdict) =>
          verdict === wantsPull?.verdict && (
            <>
              <p>{t('rule_ahead.unless_approved')}</p>
              {detour && (
                <Button icon={GitBranchPlus} onClick={detour.run}>
                  {detour.label}
                </Button>
              )}
            </>
          )
        }
      />
      {told === 'part' && <p className={names.muted}>{t('rule_ahead.part')}</p>}
    </>
  );
}
