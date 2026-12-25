import { ShieldAlert, ShieldCheck, ShieldQuestion } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Obstacle, Verdict } from '../../api/branchRules';
import { useI18n } from '../../i18n';
import { bySource, ruleWords } from '../../lib/ruleWords';
import { useKit } from '../../parts/kit';
import { OutLink } from '../../parts/OutLink';
import './rehearsal.css';

const ICONS = { blocked: ShieldAlert, maybe: ShieldQuestion, excepted: ShieldCheck };

interface Props {
  obstacles: Obstacle[];
  title: (verdict: Verdict) => string;
  /** What can be done about it. */
  advice: (verdict: Verdict) => ReactNode;
}

/** The rules that stand in the way, the worst first, and where each of them can be found. */
export function Obstacles({ obstacles, title, advice }: Props) {
  const verdicts = [...new Set(obstacles.map((obstacle) => obstacle.verdict))];
  return (
    <>
      {verdicts.map((verdict) => {
        const Icon = ICONS[verdict];
        return (
          <section key={verdict} className="obstacles" data-verdict={verdict}>
            <p className={verdict === 'blocked' ? 'rehearsal__alarm' : 'rehearsal__goal'}>
              <Icon size={16} aria-hidden /> <strong>{title(verdict)}</strong>
            </p>
            {bySource(obstacles.filter((obstacle) => obstacle.verdict === verdict)).map((group, at) => (
              <Source key={at} group={group} />
            ))}
            {advice(verdict)}
          </section>
        );
      })}
    </>
  );
}

function Source({ group }: { group: Obstacle[] }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { origin, set, page } = group[0]!;
  const source = origin === 'older' ? t('branch_rule.older') : t('rule_ahead.from', { name: set });
  return (
    <div className="obstacles__source">
      <ul data-copyable>
        {group.map(({ rule }, at) => {
          const { text, more } = ruleWords(t, rule);
          return (
            <li key={at}>
              {text}
              {more.map((line) => (
                <p key={line} className={names.muted}>
                  {line}
                </p>
              ))}
            </li>
          );
        })}
      </ul>
      {page ? <OutLink href={page}>{source}</OutLink> : <span className={names.muted}>{source}</span>}
    </div>
  );
}
