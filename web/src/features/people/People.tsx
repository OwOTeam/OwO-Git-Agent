import { Users } from 'lucide-react';
import { useMemo, useState } from 'react';
import type { Contributors, Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { arrange, MEASURES, RANGES, type Measure, type Range, type Share } from '../../lib/contributions';
import type { Resource } from '../../lib/useResource';
import { chartDay, useLocalWeeks } from '../../logic/history.calendar';
import { useKit } from '../../parts/kit';
import { Bars } from './Bars';
import './people.css';

/** Who worked on the project, how much, and when. Counted from its history. */
export function People({ found: counted, status, project }: { found: Resource<Contributors>; status: Status; project: Project }) {
  const found = useLocalWeeks(project, status, counted);
  const { t } = useI18n();
  const { Empty, Loading, Problem } = useKit();
  if (found.error) return <Problem error={found.error} onRetry={found.reload} />;
  if (!found.data) return <Loading label={t('people.loading')} />;
  if (!found.data.people.length) return <Empty icon={Users} title={t('people.none')} />;
  return <Charts data={found.data} branch={status.branch} />;
}

function Charts({ data, branch }: { data: Contributors; branch: string | null }) {
  const { t, day } = useI18n();
  const { Card, Views, names } = useKit();
  const [range, setRange] = useState<Range>('all');
  const [measure, setMeasure] = useState<Measure>('commits');
  const now = chartDay();
  const { all, shares } = useMemo(() => arrange(data, range, now), [data, range, now]);
  const sorted = [...shares].sort((a, b) => b[measure] - a[measure] || b.commits - a.commits);
  const highest = (bars: Share['bars']) => Math.max(...bars.map((bar) => bar[measure]));
  const highestOfOne = Math.max(1, ...shares.map((share) => highest(share.bars)));
  const title = t(`people.${measure}`);
  const charted = useCharted(measure);
  return (
    <div className="people">
      <div className="people__filters">
        <Views
          label={t('people.range')}
          value={range}
          options={RANGES.map((id) => ({ id, label: t(`people.range_${id}`) }))}
          onChange={(id) => setRange(id as Range)}
        />
        <Views
          label={t('people.measure')}
          value={measure}
          options={MEASURES.map((id) => ({ id, label: t(`people.${id}`) }))}
          onChange={(id) => setMeasure(id as Measure)}
        />
      </div>
      <Card title={title}>
        <p className={names.muted}>
          {t('people.period', { from: day(all[0]!.from), to: day(all.at(-1)!.to), branch: branch ?? 'HEAD' })}
        </p>
        <Bars large {...charted(all)} highest={highest(all)} label={t('people.chart', { measure: title })} />
      </Card>
      {sorted.length === 0 && <p className={names.muted}>{t('people.none_in_range')}</p>}
      <ol className="people__list" aria-label={t('people.title')}>
        {sorted.map((share, at) => (
          <li key={share.person.emails[0] ?? share.person.name}>
            <PersonCard share={share} place={at + 1} measure={measure} highest={highestOfOne} />
          </li>
        ))}
      </ol>
      {data.others > 0 && <p className={names.muted}>{t('people.others', { count: data.others })}</p>}
      <p className={names.muted}>{t('people.how')}</p>
    </div>
  );
}

interface CardProps {
  share: Share;
  place: number;
  measure: Measure;
  highest: number;
}

function PersonCard({ share, place, measure, highest }: CardProps) {
  const { t, number } = useI18n();
  const { Card, names } = useKit();
  const { person } = share;
  const charted = useCharted(measure);
  return (
    <Card>
      <div className="person">
        <span className="person__face" aria-hidden>
          {initials(person.name)}
        </span>
        <span className="person__name">
          <strong>{person.name}</strong>
          <span className={names.muted} title={person.emails.join('\n')}>
            {person.emails.length > 1
              ? t('people.emails', { email: person.emails[0]!, count: person.emails.length - 1 })
              : person.emails[0]}
          </span>
        </span>
        <span className={names.muted}>#{place}</span>
      </div>
      <p className="person__numbers">
        <strong>{t('people.commits_count', { count: share.commits, number: number(share.commits) })}</strong>
        <span className="person__added">+{number(share.added)}</span>
        <span className="person__removed">−{number(share.removed)}</span>
      </p>
      <Bars
        {...charted(share.bars)}
        highest={highest}
        label={t('people.chart_of', { name: person.name, measure: t(`people.${measure}`) })}
      />
    </Card>
  );
}

/** The bars of one measure, and how to say it. */
function useCharted(measure: Measure) {
  const { t, number } = useI18n();
  return (bars: Share['bars']) => ({
    bars: bars.map((bar) => ({ from: bar.from, to: bar.to, value: bar[measure] })),
    tell: (value: number) => t(`people.${measure}_count`, { count: value, number: number(value) }),
  });
}

/** Two letters of a name in letters, one sign of a name in Chinese. */
function initials(name: string): string {
  const words = name.split(/[\s._-]+/).filter(Boolean);
  const first = [...(words[0] ?? '?')][0]!;
  const last = words.length > 1 ? [...words.at(-1)!][0]! : '';
  return (first + (/\p{Script=Han}/u.test(first) ? '' : last)).toUpperCase();
}
