import { useState, type ReactNode } from 'react';
import type { Project, ProjectTokens as Counted, TalkTokens, TokenSum } from '../../api/types';
import { useI18n } from '../../i18n';
import type { ActorId } from '../../lib/actors';
import { modelName } from '../../lib/modelName';
import { isMostlyCached, longest, partsOf, TOKEN_KINDS, wouldKind } from '../../lib/tokens';
import { allTokens } from '../../lib/usage';
import { AGENT_NAMES } from '../../logic/agents';
import { talkName } from '../../logic/cardWords';
import { DIVISIONS, useProjectTokens, type Division } from '../../logic/projectTokens';
import { useShell } from '../../logic/shell';
import type { TalkSources } from '../../logic/talkSources';
import { useKit } from '../../parts/kit';
import { Fact } from '../Fact';
import { Key, Strip } from '../../parts/Strip';
import './projectTokens.css';

interface Props {
  project: Project;
  sources: TalkSources;
  onOpen: (id: ActorId) => void;
}

/**
 * What a project has used from its beginning. The total is always there and takes
 * one line, because the page is there for the conversations below it. The rest
 * unfolds: the four kinds, and a line of its own for what is not known for sure.
 */
export function ProjectTokens({ project, sources, onOpen }: Props) {
  const { t, compact } = useI18n();
  const { openSettings } = useShell();
  const { Button, Disclose, Loading, Note, Problem, names } = useKit();
  const { found, missing, complete } = useProjectTokens(project, sources);
  const { data } = found;
  const some = data && data.total.requests > 0;
  const all = some ? allTokens(data.total.tokens) : 0;
  const said = all ? 'least' : some ? 'unknown' : found.error && !data ? 'failed' : complete ? 'none' : 'loading';
  return (
    <Fact label={t('tokens.line')} value={t(`tokens.line_${said}`, { number: compact(all) })}>
      <div className="tokens">
        {found.error && !data && <Problem error={found.error} onRetry={found.reload} />}
        {found.loading && <Loading label={t('tokens.loading')} />}
        {some && <Total data={data} />}
        {!some && complete && <p>{t('tokens.none')}</p>}
        {/* Not announced: it changes every two seconds. */}
        {data?.reading && <Note>{t(data.reading.all ? 'usage.reading' : 'usage.reading_begins', { ...data.reading })}</Note>}
        {data?.failed.map((agent) => <Note key={agent}>{t('tokens.failed', { name: AGENT_NAMES[agent] })}</Note>)}
        {data && data.unread > 0 && <Note>{t('usage.talks_unread', { count: data.unread })}</Note>}
        {data?.earlier && <Earlier earlier={data.earlier} />}
        {some && <Would sum={data.total} />}
        {data && missing.length > 0 && (
          <div className="tokens__missing">
            <span>{t('tokens.missing', { names: missing.join(', ') })}</span>
            <Button onClick={() => openSettings('board')}>{t('tokens.allow')}</Button>
          </div>
        )}
        {some && (
          <Disclose summary={t('tokens.more')}>
            <Divided data={data} onOpen={onOpen} />
          </Disclose>
        )}
        {!some && data && <p className={names.muted}>{t('tokens.kept')}</p>}
      </div>
    </Fact>
  );
}

function Total({ data: { total, since } }: { data: Counted }) {
  const { t, compact, day, number, percent } = useI18n();
  const { names } = useKit();
  const all = allTokens(total.tokens);
  // Requests that did not say what they used are not nothing.
  if (!all) return <p className="tokens__total">{t('tokens.unknown')}</p>;
  return (
    <>
      <p className="tokens__total">
        <strong title={number(all)}>{t('tokens.at_least', { number: compact(all) })}</strong>
        {since && <span className={names.muted}>{t('tokens.since', { day: day(since) })}</span>}
      </p>
      <Strip label={t('tokens.kinds')} all={all} parts={partsOf(total.tokens)} />
      <dl className="tokens__kinds">
        {TOKEN_KINDS.map((kind) => (
          <div key={kind}>
            <dt>
              <Key of={kind} />
              {t(`tokens.kind_${kind}`)}
            </dt>
            <dd>
              <strong title={number(total.tokens[kind])}>{compact(total.tokens[kind])}</strong> {percent(total.tokens[kind], all)}
            </dd>
          </div>
        ))}
      </dl>
      {isMostlyCached(total.tokens) && (
        <p className={names.muted}>{t('tokens.cached', { share: percent(total.tokens.cached, all) })}</p>
      )}
    </>
  );
}

/** Before the first record. An estimate never gets into the total. */
function Earlier({ earlier: { before, days, guess } }: { earlier: NonNullable<Counted['earlier']> }) {
  const { t, compact, day } = useI18n();
  const known = { count: days, day: day(before) };
  if (!guess) return <p>{t('tokens.earlier_unknown', known)}</p>;
  return <p>{t('tokens.earlier', { ...known, average: compact(guess.average), number: compact(guess.tokens) })}</p>;
}

/** Nobody has paid it, or only a part of it. */
function Would({ sum }: { sum: TokenSum }) {
  const { t, money, number } = useI18n();
  const kind = wouldKind(sum);
  if (kind === 'unknown') return <p>{t('tokens.would_unknown')}</p>;
  const cost = money(sum.would);
  if (kind === 'part') return <p>{t('tokens.would_least', { cost, count: sum.unpriced, number: number(sum.unpriced) })}</p>;
  return <p>{t('tokens.would', { cost })}</p>;
}

interface Row {
  key: string;
  name: ReactNode;
  mark?: ReactNode;
  more?: string;
  sum: TokenSum;
}

/** The same sum, divided in four ways. Every row says its numbers, so it is a table as well. */
function Divided({ data, onOpen }: { data: Counted; onOpen: Props['onOpen'] }) {
  const { t, day } = useI18n();
  const { Disclose, Views, names } = useKit();
  const [division, setDivision] = useState<Division>('months');
  const rows = useRows(data, onOpen)[division];
  // A conversation can only be listed as long as somebody may read it.
  const shown = DIVISIONS.filter((id) => id !== 'talks' || data.talks.length > 0);
  return (
    <div className="tokens__more">
      <Views
        label={t('tokens.by')}
        value={division}
        options={shown.map((id) => ({ id, label: t(`tokens.by_${id}`) }))}
        onChange={(id) => setDivision(id as Division)}
      />
      {division === 'talks' && <p className={names.muted}>{t('tokens.talks_text')}</p>}
      <Rows label={t(`tokens.by_${division}`)} rows={rows} />
      {data.total.untold > 0 && <p className={names.muted}>{t('tokens.untold', { count: data.total.untold })}</p>}
      <Disclose summary={t('usage.how_title')}>
        <p className={names.muted}>{t('tokens.how')}</p>
        <p className={names.muted}>{t('tokens.kept')}</p>
        <p className={names.muted}>
          {t('tokens.price_how', { day: day(data.prices_checked) })}
          {data.agents.includes('codex') && ` ${t('usage.talks_speed')}`}
        </p>
        {data.agents.length > 0 && <p className={names.muted}>{t('usage.talks_private')}</p>}
      </Disclose>
    </div>
  );
}

function useRows(data: Counted, onOpen: Props['onOpen']): Record<Division, Row[]> {
  const { t, day, yearMonth } = useI18n();
  const { Tag } = useKit();
  const who = (by: Counted['spenders'][number]['by']) => (by === 'own' ? t('tokens.own') : AGENT_NAMES[by]);
  const name = (talk: TalkTokens) => {
    if (talk.title === null) return t('tokens.gone');
    const title = talkName({ title: talk.title }, t);
    if (!talk.open) return title;
    return (
      <button type="button" className="tokens__open" onClick={() => onOpen({ agent: talk.agent, id: talk.talk })}>
        {title}
      </button>
    );
  };
  return {
    months: data.months.map((sum) => ({ key: sum.month, name: yearMonth(sum.month), sum })),
    models: data.models.map((sum) => ({ key: `${sum.by} ${sum.model}`, name: modelName(sum.model), more: who(sum.by), sum })),
    spenders: data.spenders.map((sum) => ({ key: sum.by, name: who(sum.by), sum })),
    talks: data.talks.map((sum) => ({
      key: `${sum.agent} ${sum.talk}`,
      name: name(sum),
      mark: sum.task && <Tag>{t('tokens.task')}</Tag>,
      more: [AGENT_NAMES[sum.agent], day(sum.at), sum.title !== null && !sum.open && t('tokens.trashed')].filter(Boolean).join(' · '),
      sum,
    })),
  };
}

function Rows({ label, rows }: { label: string; rows: Row[] }) {
  const { t, compact, money, number } = useI18n();
  const { names } = useKit();
  const most = longest(rows.map(({ sum }) => sum));
  const would = (sum: TokenSum) => {
    const kind = wouldKind(sum);
    return t(kind === 'unknown' ? 'usage.would_unknown' : kind === 'part' ? 'usage.would_least' : 'usage.would', { cost: money(sum.would) });
  };
  return (
    <ul className="tokens__list" aria-label={label}>
      {rows.map(({ key, name, mark, more, sum }) => {
        const all = allTokens(sum.tokens);
        const [input, cache_write, output, cached] = TOKEN_KINDS.map((kind) => compact(sum.tokens[kind]));
        return (
          <li key={key}>
            <span className="tokens__name">
              <strong>{name}</strong>
              {mark}
              {more && <span className={names.muted}>{more}</span>}
            </span>
            <strong className="tokens__sum" title={number(all)}>
              {all ? compact(all) : t('talks.unknown')}
            </strong>
            <Strip all={most} parts={partsOf(sum.tokens)} />
            {all > 0 && (
              <span className={names.muted}>
                {t('tokens.split', { input: input!, cache_write: cache_write!, output: output!, cached: cached! })} · {would(sum)}
              </span>
            )}
          </li>
        );
      })}
    </ul>
  );
}
