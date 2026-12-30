import { Check, Copy, KeyRound, ListTree, Undo2 } from 'lucide-react';
import type { Leak, LeakAnswer, LeakPlace } from '../../api/leaks';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { groupOf } from '../../lib/leaks';
import { useLeakName, useLeakNote } from '../../logic/leaks';
import { useTools } from '../../logic/tools';
import { useKit } from '../../parts/kit';
import { OutLink } from '../../parts/OutLink';

const FIRST_PLACES = 2;

interface Props {
  project: Project;
  leak: Leak;
  busy: boolean;
  onAnswer: (answer: LeakAnswer) => void;
}

/** One secret: what it is, who can have read it, where it is, and what became of it. */
export function LeakItem({ project, leak, busy, onAnswer }: Props) {
  const { t } = useI18n();
  const { Button, Disclose, Tag, names } = useKit();
  const { open } = useTools();
  const nameOf = useLeakName();
  const copyNote = useLeakNote(project);
  const { service, hint, reach, answer, places, more_places: more, still_there: still, page } = leak;
  const group = groupOf(leak);
  const now = still === null ? 'maybe' : still ? 'there' : 'gone';
  const rest = places.length - FIRST_PLACES + more;
  return (
    <li className="leak">
      <header>
        <h4>{nameOf(leak)}</h4>
        {hint && <span className={`${names.mono} ${names.muted}`}>{hint}</span>}
        {group === 'urgent' && (
          <Tag tone="problem" icon={KeyRound}>
            {t('leaks.tag_urgent')}
          </Tag>
        )}
        {answer === 'later' && <Tag>{t('leaks.tag_later')}</Tag>}
        {answer === 'replaced' && (
          <Tag tone="good" icon={Check}>
            {t('leaks.replaced')}
          </Tag>
        )}
        {answer === 'not_secret' && <Tag tone="over">{t('secrets.not_secret')}</Tag>}
      </header>
      <p>
        {t(`leaks.reach_${reach}`)} · {t(`leaks.now_${now}`)}
      </p>
      <Places places={places.slice(0, FIRST_PLACES)} />
      {rest > 0 && (
        <Disclose summary={t('leaks.more_places', { count: rest })}>
          <Places places={places.slice(FIRST_PLACES)} />
          {more > 0 && <p className={names.muted}>{t('leaks.not_listed', { count: more })}</p>}
        </Disclose>
      )}
      <div className={names.row}>
        {group === 'done' ? (
          <Button icon={Undo2} busy={busy} onClick={() => onAnswer('open')}>
            {t('leaks.open_again')}
          </Button>
        ) : (
          <>
            {/* The first step comes first. */}
            {page && <OutLink href={page}>{t('leaks.page', { service: service ?? '' })}</OutLink>}
            {group === 'local' && (
              <Button icon={ListTree} onClick={() => open({ kind: 'tidy', project })}>
                {t('secrets.tidy')}
              </Button>
            )}
            {group !== 'local' && (
              <Button icon={Check} busy={busy} onClick={() => onAnswer('replaced')}>
                {t('leaks.mark_replaced')}
              </Button>
            )}
            {group === 'urgent' && answer !== 'later' && (
              <Button busy={busy} onClick={() => onAnswer('later')}>
                {t('leaks.later')}
              </Button>
            )}
            <Button kind="quiet" busy={busy} onClick={() => onAnswer('not_secret')}>
              {t('leaks.mark_not_secret')}
            </Button>
            <Button icon={Copy} onClick={() => void copyNote(leak)}>
              {t('leaks.copy')}
            </Button>
          </>
        )}
      </div>
    </li>
  );
}

function Places({ places }: { places: LeakPlace[] }) {
  const { t, number, ago, dateTime } = useI18n();
  const { names } = useKit();
  return (
    <ul className="leak__places">
      {places.map(({ commit, path, line, date }) => (
        <li key={`${commit}:${path}:${line}`}>
          <span className={names.mono}>{path}</span>
          <span className={names.muted}>
            {line !== null && <span>{t('secrets.line', { number: number(line) })}</span>}
            <span className={`${names.mono} no-break`}>{commit.slice(0, 8)}</span>
            {date && <time dateTime={date} title={dateTime(date)}>{ago(date)}</time>}
          </span>
        </li>
      ))}
    </ul>
  );
}
