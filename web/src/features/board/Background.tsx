import { Bot, CircleHelp, Download, FlaskConical, Hammer, Hourglass, Layers, MessageSquare, Server, SquareTerminal, type LucideIcon } from 'lucide-react';
import { useId, useState } from 'react';
import type { JobCategory, JobTime, WorkActor, WorkEnd, WorkJob, WorkPage } from '../../api/types';
import { useI18n } from '../../i18n';
import { isHelper, type ActorId, type Branch } from '../../lib/actors';
import { talkName } from '../../logic/cardWords';
import { useBesideLine, useClock } from '../../logic/conversations';
import { useKit } from '../../parts/kit';
import { Fact } from '../Fact';
import { RESULTS, STEPS, type Look } from '../../parts/results';
import { CodeText, Command } from '../code';
import { Presence } from './Presence';
import { Thing, Things } from './Things';
import './talks.css';

/** Nothing here moves: a word and a picture say what kind of work it is. */
const CATEGORIES: Record<JobCategory, LucideIcon> = {
  test: FlaskConical,
  build: Hammer,
  download: Download,
  service: Server,
  wait: Hourglass,
  other: SquareTerminal,
};

const OUTCOMES: Record<WorkEnd, Look> = {
  running: STEPS.running,
  done: STEPS.done,
  failed: STEPS.failed,
  stopped: STEPS.refused,
  unclear: { icon: CircleHelp, tone: 'over' },
};

/** More of them are shown on demand. */
const FIRST = 8;
/** The program lists no more than this. */
const MOST = 200;

function Outcome({ end }: { end: WorkEnd }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  return <Tag {...OUTCOMES[end]}>{t(`talks.end_${end}`)}</Tag>;
}

/** In the list of conversations: how much goes on beside it, and how it ended. */
export function BesideLine({ actor }: { actor: WorkActor }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  const words = useBesideLine()(actor);
  const failed = actor.beside.failed && t('talks.beside_failed', { count: actor.beside.failed });
  const [before, after] = failed ? words.split(failed) : [words];
  return words ? (
    <span className="beside-line">
      <Layers size={14} aria-hidden />
      <span>{before}{failed ? <Tag {...RESULTS.failed}>{failed}</Tag> : null}{after}</span>
    </span>
  ) : null;
}

/** On a card: only what still runs, because that is what the user waits for. */
export function RunningMark({ count }: { count: number }) {
  const { t } = useI18n();
  if (!count) return null;
  return (
    <>
      <span className="card-who card-running">
        <Layers size={14} aria-hidden />
        <span>{t('talks.running_behind', { count })}</span>
      </span>{' '}
      ·{' '}
    </>
  );
}

/** Commands in the background: how long each kind took, and then one after the other. */
export function Background({ page: { jobs, took, jobs_unsaid } }: { page: WorkPage }) {
  const { t } = useI18n();
  const { Button, Card, names } = useKit();
  const [all, showAll] = useState(false);
  useClock(jobs.some((job) => job.end === 'running'));
  const count = took.reduce((sum, one) => sum + one.count, 0);
  const more = jobs_unsaid && <p className={names.muted}>{t('talks.jobs_codex')}</p>;
  if (!count) return more ? <Card title={t('talks.jobs')}>{more}</Card> : null;
  const shown = all ? jobs : jobs.slice(0, FIRST);
  return (
    <Card title={t('talks.jobs_title', { count })}>
      <Kinds times={took} />
      <ul className="chores" aria-label={t('talks.jobs')}>
        {shown.map((job) => (
          <Job key={job.id} job={job} />
        ))}
      </ul>
      {shown.length < jobs.length && (
        <Button kind="quiet" onClick={() => showAll(true)}>
          {t('talks.jobs_more', { count: jobs.length - shown.length })}
        </Button>
      )}
      {all && count > jobs.length && <p className={names.muted}>{t('talks.jobs_most', { count: MOST })}</p>}
      {more}
    </Card>
  );
}

function Kinds({ times }: { times: JobTime[] }) {
  const { t } = useI18n();
  return (
    <ul className="chore-kinds" aria-label={t('talks.jobs_kinds')}>
      {times.map((one) => (
        <Kind key={one.category} time={one} />
      ))}
    </ul>
  );
}

/** One line above all conversations: how much time went into tests, builds and waiting. */
export function Week({ times }: { times: JobTime[] }) {
  const { t, span } = useI18n();
  const { names } = useKit();
  const told = times.filter(({ seconds }) => seconds > 0).sort((one, other) => other.seconds - one.seconds);
  if (!told.length) return null;
  const [most, ...others] = told.map(({ category, seconds }) => `${t(`talks.job_${category}`)} ${span(seconds)}`);
  return (
    <Fact label={t('talks.week')} value={most!} more={others.join(' · ')}>
      <div className="actors__week">
        <Kinds times={times} />
        <p className={names.muted}>{t('talks.week_note')}</p>
      </div>
    </Fact>
  );
}

function Kind({ time }: { time: JobTime }) {
  const { t, span } = useI18n();
  const { names } = useKit();
  const Icon = CATEGORIES[time.category];
  const ended = time.count - time.running - time.unclear;
  const words = [
    t('talks.jobs_count', { count: time.count }),
    ended > 0 &&
      (time.added === time.seconds
        ? span(time.seconds)
        : t('talks.jobs_took', { time: span(time.seconds), added: span(time.added) })),
    time.waits && t('talks.jobs_waits'),
    time.running > 0 && t('talks.beside_running', { count: time.running }),
    time.unclear > 0 && t('talks.jobs_unclear', { count: time.unclear }),
  ];
  return (
    <li>
      <Icon size={16} aria-hidden />
      <span>
        <strong>{t(`talks.job_${time.category}`)}</strong> <span className={names.muted}>{words.filter(Boolean).join(' · ')}</span>
      </span>
    </li>
  );
}

function Job({ job }: { job: WorkJob }) {
  const { t, ago, dateTime, span } = useI18n();
  const { Disclose, names } = useKit();
  const Icon = CATEGORIES[job.category];
  const kind = t(`talks.job_${job.category}`);
  const time = job.end === 'running' ? t('talks.job_since', { ago: ago(job.from) }) : job.seconds === null ? t('talks.job_no_end') : span(job.seconds);
  return (
    <li className="chore">
      <Icon size={16} aria-hidden />
      <div>
        <span className="actor__top">
          {/* Without words of the agent, the kind of work has to do. */}
          <strong><CodeText text={job.note || kind} inline /></strong>
          <Outcome end={job.end} />
        </span>
        <span className={names.muted}>
          {job.note && `${kind} · `}
          {time}
          {job.waits && ` · ${t('talks.jobs_waits')}`} ·{' '}
          <time dateTime={job.from}>{dateTime(job.from)}</time>
        </span>
        {job.command && (
          <Disclose summary={t('talks.job_command')}>
            <pre className={names.raw}>
              <Command text={job.command} />
            </pre>
          </Disclose>
        )}
      </div>
    </li>
  );
}

/** Whom a conversation sent out, and below each helper whom that one sent out. */
export function Branches({ branches, onOpen }: { branches: Branch[]; onOpen: (id: ActorId) => void }) {
  const { t, span } = useI18n();
  const list = useId();
  /** The call of a helper knows how it ended. The others say it themselves. */
  const isTold = (actor: WorkActor) => isHelper(actor) && actor.end !== null;
  const idOf = (actor: WorkActor) => `${list}${actor.id}`;
  const about = (actor: WorkActor) => {
    if (!isTold(actor)) return <Presence actor={actor} id={idOf(actor)} />;
    const seconds = (Date.parse(actor.active_at) - Date.parse(actor.began_at)) / 1000;
    return (
      <>
        <Outcome end={actor.end!} /> {actor.end !== 'running' && seconds >= 1 && span(seconds)}
      </>
    );
  };
  return (
    <Things>
      {branches.map(({ actor, helpers }) => (
        <Thing
          key={actor.id}
          icon={isHelper(actor) ? Bot : MessageSquare}
          onOpen={() => onOpen(actor)}
          note={about(actor)}
          describedBy={isTold(actor) ? undefined : idOf(actor)}
          below={helpers.length > 0 && <Branches branches={helpers} onOpen={onOpen} />}
        >
          <CodeText text={talkName(actor, t)} inline />
        </Thing>
      ))}
    </Things>
  );
}
