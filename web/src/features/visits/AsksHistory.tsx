import { MessagesSquare, OctagonX, Trash2 } from 'lucide-react';
import { useRef, useState } from 'react';
import { ApiError } from '../../api/client';
import type { TalkAsk } from '../../api/talkAsks';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { projectLabels } from '../../lib/addedConsent';
import { estimatedTalkTokens } from '../../lib/talkAskWords';
import { allTokens } from '../../lib/usage';
import { AGENT_NAMES } from '../../logic/agents';
import { useTalkAsks } from '../../logic/talkAsks';
import { useFamily } from '../../logic/trees';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import { DESK_ITEMS } from '../../parts/results';
import { Details } from '../../parts/Unfold';
import { ProjectSelect } from '../ProjectSelect';
import { AskText } from './AskText';

export function AsksHistory({ projects }: { projects: Project[] }) {
  const { t, number } = useI18n();
  const { Button, Empty, Field, Loading, Problem, names } = useKit();
  const { home, open } = useFamily();
  const [picked, setPicked] = useState(() => open ? home(open).id : projects.length === 1 ? projects[0]!.id : '');
  const project = projects.find(({ id }) => id === picked);
  const labels = new Map(projectLabels(projects).map(({ id, label }) => [id, label]));
  const labelOf = ({ id, name }: Project) => labels.get(id) ?? name;
  const { data, error, loading, reload, busy, stop, clear } = useTalkAsks(project && { id: project.id, name: labelOf(project) });
  const finished = data?.asks.some(({ state }) => state !== 'running');
  return (
    <>
      {projects.length > 0 && (
        <Field label={t('talk_asks.project')}>
          <ProjectSelect projects={projects} all={t('talk_asks.choose')} value={project?.id ?? ''} onChange={setPicked} labelOf={labelOf} />
        </Field>
      )}
      {!projects.length && <Empty icon={MessagesSquare} title={t('talk_asks.empty')} />}
      {error && <Problem error={error} onRetry={reload} />}
      {loading && <Loading />}
      {data && (
        <>
          <div className={`${names.row} talk-asks__actions`}>
            <p className={names.muted}>
              {t('talk_asks.left', { count: data.left_this_hour, number: number(data.left_this_hour) })}
            </p>
            <Button icon={Trash2} kind="remove" busy={busy === 'clear'} disabled={!finished || busy !== null || !!error} onClick={() => void clear()}>
              {t('talk_asks.clear')}
            </Button>
          </div>
          {data.asks.length ? (
            <Gliding className="visits__groups" aria-label={t('talk_asks.history')}>
              {data.asks.map((ask) => <AskRow key={ask.id} ask={ask} busy={busy} stop={stop} />)}
            </Gliding>
          ) : <Empty icon={MessagesSquare} title={t('talk_asks.empty')} />}
        </>
      )}
    </>
  );
}

function AskRow({ ask, busy, stop }: { ask: TalkAsk; busy: string | null; stop: (id: string) => void }) {
  const words = useI18n();
  const { t, dateTime, number, money, explain } = words;
  const { Button, Tag, names } = useKit();
  const summary = useRef<HTMLElement>(null);
  const from = ask.asker.name ?? t('visits.nameless');
  const to = AGENT_NAMES[ask.agent];
  const route = `${from} → ${to}`;
  const title = ask.title || ask.talk;
  const tokens = ask.tokens === null ? null : allTokens(ask.tokens);
  const length = estimatedTalkTokens(ask.talk_tokens, words);
  const size = length === null ? t('talk_asks.length_unknown') : t('talk_asks.length', { tokens: length });
  const used = tokens === null
    ? t('talk_asks.usage_unknown')
    : t('talk_asks.used', { tokens: t('usage.tokens', { count: tokens, number: number(tokens) }) });
  const cost = ask.cost === null ? t('usage.unknown')
    : ask.cost === 0 && ask.payer === 'subscription' ? t('usage.paid_plan')
      : money(ask.cost);
  return (
    <li className="talk-asks__row">
      <Details className="visits__fold" inside="talk-asks__details">
        <summary ref={summary}>
          <strong className="talk-asks__route" title={route}><bdi>{from}</bdi> → {to}</strong>
          <span className="visits__what" title={title}><bdi>{title}</bdi></span>
          <Tag {...DESK_ITEMS[ask.state]}>{t(`talk_asks.state_${ask.state}`)}</Tag>
          <span className={`${names.muted} talk-asks__about`}>
            <time dateTime={ask.started_at}>{dateTime(ask.started_at)}</time>
            {/* While it runs, nobody knows yet what it takes. */}
            {` · ${ask.state === 'running' ? size : `${size} · ${used} · ${cost}`}`}
          </span>
        </summary>
        <AskText label={t('talk_asks.question')} text={ask.question} />
        {ask.answer !== null && <AskText label={t('talk_asks.answer')} text={ask.answer} />}
        {ask.error && <p className={names.muted}>{explain(new ApiError(ask.error.replace(/^\d+_/, '')))}</p>}
      </Details>
      {ask.state === 'running' && (
        <Button
          icon={OctagonX}
          kind="caution"
          busy={busy === `stop:${ask.id}`}
          disabled={busy !== null}
          onClick={() => { summary.current?.focus(); stop(ask.id); }}
        >
          {t('talk_asks.stop')}
        </Button>
      )}
    </li>
  );
}
