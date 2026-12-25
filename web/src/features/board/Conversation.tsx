import { Bot, FileText, GitCommitHorizontal, MessageSquare, NotebookPen, Square, SquareCheck, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Project, WorkPage } from '../../api/types';
import { useI18n } from '../../i18n';
import { isHelper, type ActorId } from '../../lib/actors';
import { modelName } from '../../lib/modelName';
import { AGENT_NAMES } from '../../logic/agents';
import type { BoardState } from '../../logic/board';
import { cardTitle, placeName, talkName } from '../../logic/cardWords';
import { originOf, useConversation, type Conversations } from '../../logic/conversations';
import { goToCommit } from '../../logic/goto';
import { useOpenFile } from '../../logic/openFile';
import { useOpenTalk } from '../../logic/talk';
import { placeOf } from '../../lib/places';
import { useKit } from '../../parts/kit';
import { Presence } from './Presence';
import './talks.css';

interface Props {
  id: ActorId;
  project: Project;
  state: BoardState;
  talks: Conversations;
}

/** One conversation: what it is for, how far it is, and what came of it. */
export function Conversation({ id, project, state, talks }: Props) {
  const { t } = useI18n();
  const { Button, Loading, Problem, Window } = useKit();
  const talk = useOpenTalk(project);
  const { data, error, reload } = useConversation(project, id);
  const actor = data?.actor ?? talks.named(id);
  const close = () => state.parts.open(null);
  const source = actor && !isHelper(actor) && { agent: id.agent, talk: id.id, title: actor.title, at: actor.active_at, quote: '' };
  return (
    <Window
      title={actor ? talkName(actor, t) : t('talks.one')}
      wide
      onClose={close}
      footer={
        source && (
          <Button icon={MessageSquare} onClick={() => void talk.open(source)}>
            {t('talk.go_on')}
          </Button>
        )
      }
    >
      {data ? (
        <Details page={data} project={project} state={state} talks={talks} />
      ) : error ? (
        <Problem error={error} onRetry={reload} />
      ) : (
        <Loading />
      )}
    </Window>
  );
}

function Details({ page, project, state, talks }: Omit<Props, 'id'> & { page: WorkPage }) {
  const { t } = useI18n();
  const { Card, names } = useKit();
  const openFile = useOpenFile();
  const { actor, goal, steps, files, commits } = page;
  const { parts } = state;
  const children = talks.children(actor);
  const cards = talks.cards(actor);
  const done = steps.filter((step) => step.done).length;
  return (
    <div className="actor-page">
      <Facts page={page} project={project} state={state} talks={talks} />
      {goal && (
        <Card title={t('talks.goal')}>
          <p className="prose">{goal}</p>
        </Card>
      )}
      {steps.length > 0 && (
        <Card title={t('talks.steps_title', { done, all: steps.length })}>
          <ul className="actor-steps">
            {steps.map(({ text, done: isDone }, at) => (
              <li key={`${at} ${text}`}>
                {isDone ? <SquareCheck size={16} role="img" aria-label={t('talks.done')} /> : <Square size={16} role="img" aria-label={t('talks.open')} />}
                <span>{text}</span>
              </li>
            ))}
          </ul>
        </Card>
      )}
      <Card title={t('talks.files_title', { count: files.length })}>
        {files.length > 0 && (
          <Things>
            {files.map(({ path, elsewhere }) => (
              <Thing
                key={`${elsewhere} ${path}`}
                icon={FileText}
                // A file of another work tree can look different here, or not be there at all.
                onOpen={elsewhere ? undefined : () => openFile(path)}
                note={elsewhere && t('talks.elsewhere', { folder: elsewhere })}
              >
                <span className={names.mono}>{path}</span>
              </Thing>
            ))}
          </Things>
        )}
        <p className={names.muted}>{t('talks.files_note')}</p>
      </Card>
      {commits.length > 0 && (
        <Card title={t('talks.commits_title', { count: commits.length })}>
          <Things>
            {commits.map(({ id, subject }) => (
              <Thing key={id} icon={GitCommitHorizontal} onOpen={() => goToCommit(project, id)} note={<span className={names.mono}>{id.slice(0, 8)}</span>}>
                {subject || id.slice(0, 8)}
              </Thing>
            ))}
          </Things>
        </Card>
      )}
      {children.length > 0 && (
        <Card title={t('talks.children_title', { count: children.length })}>
          <Things>
            {children.map((child) => (
              <Thing key={child.id} icon={isHelper(child) ? Bot : MessageSquare} onOpen={() => parts.open(child)} note={<Presence actor={child} />}>
                {talkName(child, t)}
              </Thing>
            ))}
          </Things>
        </Card>
      )}
      {cards.length > 0 && (
        <Card title={t('talks.cards_title', { count: cards.length })}>
          <Things>
            {cards.map((card) => (
              <Thing
                key={card.id}
                icon={NotebookPen}
                note={placeName(placeOf(card), t)}
                onOpen={() => {
                  parts.open(null);
                  state.open(card.id);
                }}
              >
                {cardTitle(card, t)}
              </Thing>
            ))}
          </Things>
        </Card>
      )}
      <Usage page={page} />
    </div>
  );
}

function Facts({ page: { actor }, project, state, talks }: Omit<Props, 'id'> & { page: WorkPage }) {
  const { t, ago, dateTime } = useI18n();
  const { Card, names } = useKit();
  const parent = actor.parent && talks.named({ agent: actor.agent, id: actor.parent.actor });
  const origin = originOf(actor, parent ?? undefined, t);
  return (
    <Card>
      <dl className="facts">
        <Fact name={t('talks.who')}>
          <span className="actor__top">
            {[AGENT_NAMES[actor.agent], actor.model && modelName(actor.model)].filter(Boolean).join(' · ')}
            <Presence actor={actor} />
          </span>
        </Fact>
        {actor.doing && <Fact name={t('talks.doing')}>{actor.doing}</Fact>}
        <Fact name={t('talks.began')}>{dateTime(actor.began_at)}</Fact>
        <Fact name={t('talks.last')}>
          <time dateTime={actor.active_at} title={dateTime(actor.active_at)}>
            {ago(actor.active_at)}
          </time>
        </Fact>
        {actor.branch && (
          <Fact name={t('talks.branch')}>
            <span className={names.mono}>{actor.branch}</span>
          </Fact>
        )}
        {actor.folder !== project.path && (
          <Fact name={t('talks.folder')}>
            <span className={names.mono}>{actor.folder}</span>
          </Fact>
        )}
        {origin && (
          <Fact name={t('talks.origin')}>
            {parent ? (
              <button type="button" className="card-source" onClick={() => state.parts.open(parent)}>
                {origin}
              </button>
            ) : (
              origin
            )}
          </Fact>
        )}
      </dl>
    </Card>
  );
}

/** What it used. What is not in the records is unknown, which is not zero. */
function Usage({ page: { actor } }: { page: WorkPage }) {
  const { t, number, money } = useI18n();
  const { Card, names } = useKit();
  const { spent, cost, unpriced } = actor.totals;
  if (!spent) {
    return (
      <Card title={t('talks.usage')}>
        <p className={names.muted}>{t('talks.usage_unknown')}</p>
      </Card>
    );
  }
  const written = spent.cache_short + spent.cache_long;
  return (
    <Card title={t('talks.usage')}>
      <dl className="facts">
        <Fact name={t('usage.total_cost')}>{cost === null ? t('talks.unknown') : `≈ ${money(cost, 'USD')}`}</Fact>
        <Fact name={t('usage.total_input')}>{number(spent.input + spent.cache_read + written)}</Fact>
        <Fact name={t('usage.total_cached')}>{number(spent.cache_read)}</Fact>
        <Fact name={t('usage.total_output')}>{number(spent.output)}</Fact>
      </dl>
      {cost !== null && unpriced > 0 && <p className={names.muted}>{t('talks.unpriced', { count: unpriced })}</p>}
      {cost !== null && spent.estimated && <p className={names.muted}>{t('talks.estimated')}</p>}
      <p className={names.muted}>{t('talks.usage_note')}</p>
    </Card>
  );
}

const Fact = ({ name, children }: { name: string; children: ReactNode }) => (
  <div>
    <dt>{name}</dt>
    <dd>{children}</dd>
  </div>
);

const Things = ({ children }: { children: ReactNode }) => <ul className="actor-things">{children}</ul>;

/** Something that came of the work, and leads to where it is. */
function Thing({ icon: Icon, onOpen, note, children }: { icon: LucideIcon; onOpen?: () => void; note?: ReactNode; children: ReactNode }) {
  const { names } = useKit();
  return (
    <li>
      <Icon size={16} aria-hidden />
      {onOpen ? (
        <button type="button" className="actor-thing" onClick={onOpen}>
          {children}
        </button>
      ) : (
        <span className="actor-thing">{children}</span>
      )}
      {note && <span className={names.muted}>{note}</span>}
    </li>
  );
}
