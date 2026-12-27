import { ArrowUpToLine, ListOrdered, Pause, Play, Square, X } from 'lucide-react';
import { Fragment } from 'react';
import type { QueueEntry, QueueState } from '../../api/queue';
import { useI18n } from '../../i18n';
import { commandWords } from '../../lib/commandColours';
import { hasStarted, runs } from '../../lib/queue';
import { useQueue, useQueueCourse } from '../../logic/queue';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import { MESSAGES, RESULTS, type Look } from '../../parts/results';
import { Pieces } from '../code';
import { QueuePrefix } from './QueuePrefix';
import './queue.css';

const LOOKS = {
  running: RESULTS.running,
  gave_way: MESSAGES.attention,
  ending: RESULTS.cancelled,
  waiting: RESULTS.waiting,
  lacks_space: MESSAGES.attention,
} as const satisfies Record<QueueState, Look>;

/** Everything heavy that runs or waits, whoever has started it. */
export function QueueWindow({ onClose }: { onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Empty, Loading, Note, Problem, Window, names } = useKit();
  const queue = useQueue();
  const { data, error, reload } = queue.view;
  const first = data?.entries.find((entry) => !hasStarted(entry));
  const footer = data && (
    <Button
      kind={data.paused ? 'primary' : undefined}
      icon={data.paused ? Play : Pause}
      busy={queue.busy === 'pause'}
      onClick={() => void queue.pause(!data.paused)}
    >
      {t(data.paused ? 'queue.go_on' : 'queue.pause')}
    </Button>
  );
  return (
    <Window title={t('queue.title')} wide onClose={onClose} footer={footer}>
      {!data && (error ? <Problem error={error} onRetry={reload} /> : <Loading />)}
      {data?.paused && <Note>{t('queue.paused')}</Note>}
      {data && !data.entries.length && (
        <Empty icon={ListOrdered} title={t('queue.none')}>
          <p className={names.muted}>{t('queue.none_text')}</p>
          <QueuePrefix />
        </Empty>
      )}
      {data && data.entries.length > 0 && (
        <Gliding as="ol" className="queue" aria-label={t('queue.title')}>
          {data.entries.map((entry) => (
            <Item key={entry.id} entry={entry} queue={queue} first={entry.id === first?.id} />
          ))}
        </Gliding>
      )}
    </Window>
  );
}

/** `first`: nobody waits before it, so it cannot jump. */
function Item({ entry, queue, first }: { entry: QueueEntry; queue: ReturnType<typeof useQueue>; first: boolean }) {
  const { t } = useI18n();
  const { Button, IconButton, Tag, names } = useKit();
  const course = useQueueCourse();
  const { id, command, state, importance, overdue } = entry;
  const level = importance !== 'normal' && t(`queue.level_${importance}`);
  const reason = overdue && t('queue.overdue');
  const about = [entry.project, entry.branch, t(`queue.who_${entry.who}`), level, reason].filter(Boolean).join(' · ');
  return (
    <li className="queue__item">
      <div className="queue__head">
        <code data-copyable>
          {commandWords(command).map((word, at) => (
            <Fragment key={at}>
              {at > 0 && ' '}
              <span>
                <Pieces pieces={word} />
              </span>
            </Fragment>
          ))}
        </code>
        <Tag {...LOOKS[state]}>{t(`queue.${state}`)}</Tag>
      </div>
      <p className={names.muted} title={entry.folder}>
        {about}
      </p>
      <div className="queue__foot">
        <p>{course(entry)}</p>
        {runs(entry) && (
          <Button
            kind="caution"
            icon={Square}
            label={t('queue.stop_it', { command })}
            busy={queue.busy === `cancel ${id}`}
            onClick={() => void queue.cancel(entry)}
          >
            {t('queue.stop')}
          </Button>
        )}
        {!hasStarted(entry) && state !== 'ending' && (
          <div className="queue__acts">
            {!first && (
              <IconButton
                icon={ArrowUpToLine}
                label={t('queue.jump_it', { command })}
                busy={queue.busy === `jump ${id}`}
                onClick={() => void queue.jump(entry)}
              />
            )}
            <IconButton
              icon={X}
              label={t('queue.cancel_it', { command })}
              busy={queue.busy === `cancel ${id}`}
              onClick={() => void queue.cancel(entry)}
            />
          </div>
        )}
      </div>
    </li>
  );
}
