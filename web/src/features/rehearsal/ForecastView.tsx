import { ArrowRight, GitBranchPlus, Globe, Lock } from 'lucide-react';
import type { RulesAhead } from '../../api/branchRules';
import type { Forecast, Target } from '../../api/forecast';
import { useI18n } from '../../i18n';
import type { Question } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { Obstacles } from './Obstacles';
import { Facts, hasPictures, Pictures } from './Pictures';

/** What the user's own operation will do, as part of the question about it. */
export function ForecastView({ forecast, detour }: { forecast: Forecast; detour?: Question['detour'] }) {
  const { rehearsal, to, rules } = forecast;
  // One question to GitHub without an answer is enough to read about.
  const silent = rules?.told === 'nothing';
  return (
    <div className="rehearsal">
      {to && <Goal to={to} silent={silent} />}
      {rules && !(silent && to?.public === null) && <Ahead rules={rules} detour={detour} />}
      {rehearsal && <Facts rehearsal={rehearsal} quiet />}
      {hasPictures(rehearsal) && <Pictures rehearsal={rehearsal!} live />}
    </div>
  );
}

/** Where it goes, and who can see it there. */
function Goal({ to, silent }: { to: Target; silent: boolean }) {
  const { t } = useI18n();
  const { Note, names } = useKit();
  const { branch, url, github } = to;
  return (
    <>
      <p className="rehearsal__goal">
        <ArrowRight size={16} aria-hidden />
        <span>{branch ? t('rehearse.to_branch', { branch, url }) : t('rehearse.to', { url })}</span>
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
      {github && to.public === null && <Note>{t(silent ? 'rehearse.github_unknown' : 'rehearse.visibility_unknown')}</Note>}
    </>
  );
}

/** What the rules of the branch on GitHub will say to it. Nothing is held back because of them. */
function Ahead({ rules, detour }: { rules: RulesAhead; detour?: Question['detour'] }) {
  const { t } = useI18n();
  const { Button, Note, names } = useKit();
  const { told, obstacles } = rules;
  const passes = told === 'all' && obstacles.every((obstacle) => obstacle.verdict === 'excepted');
  const wantsPull = obstacles.some(({ verdict, rule }) => verdict === 'blocked' && rule.kind === 'pull_request');
  return (
    <>
      <Obstacles
        obstacles={obstacles}
        title={(verdict) => t(verdict === 'excepted' && passes ? 'rule_ahead.excepted_passes' : `rule_ahead.${verdict}`)}
        advice={(verdict) =>
          verdict === 'blocked' &&
          wantsPull && (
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
      {told === 'nothing' && <Note>{t('rule_ahead.unknown')}</Note>}
    </>
  );
}
