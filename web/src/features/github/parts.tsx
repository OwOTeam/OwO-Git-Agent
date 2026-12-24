import { Ban, Check, CircleDashed, CircleX, Clock, Loader2, MessageSquare, SkipForward, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Comment, RunState } from '../../api/types';
import { useI18n } from '../../i18n';
import type { Resource } from '../../lib/useResource';
import type { ListState, useComment } from '../../logic/issues';
import { useKit, type Tone } from '../../parts/kit';
import { OutLink } from '../../parts/OutLink';
import { Prose } from '../preview/Prose';

/** Only a failure needs somebody, so only a failure has a colour. */
const STATES: Record<RunState, [LucideIcon, Tone]> = {
  waiting: [Clock, 'plain'],
  running: [Loader2, 'active'],
  passed: [Check, 'plain'],
  failed: [CircleX, 'problem'],
  cancelled: [Ban, 'plain'],
  skipped: [SkipForward, 'plain'],
};

export function StateTag({ state }: { state: RunState }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  const [icon, tone] = STATES[state] ?? [CircleDashed, 'plain'];
  return (
    <Tag icon={icon} tone={tone}>
      {t(`run.state_${state}`)}
    </Tag>
  );
}

/** `1 min 12 s` */
export function useDuration() {
  const { t } = useI18n();
  return (from: string | null, to: string | null) => {
    if (!from) return '';
    const seconds = Math.max(0, Math.round((new Date(to ?? Date.now()).getTime() - new Date(from).getTime()) / 1000));
    const minutes = Math.floor(seconds / 60);
    return minutes ? t('run.minutes', { minutes, seconds: seconds % 60 }) : t('run.seconds', { seconds });
  };
}

interface ListProps {
  list: { first: Resource<unknown>; all: unknown[]; hasMore: boolean; loadingMore: boolean; more: () => Promise<unknown> };
  label: string;
  /** What to say when there is nothing. */
  empty: ReactNode;
  children: ReactNode;
}

/** Waiting, failure, nothing, and the rest of a long list. */
export function PagedList({ list, label, empty, children }: ListProps) {
  const { t } = useI18n();
  const { Button, Loading, Problem, Rows } = useKit();
  const { first } = list;
  if (!first.data) return first.error ? <Problem error={first.error} onRetry={first.reload} /> : <Loading />;
  if (!list.all.length) return empty;
  return (
    <>
      <Rows label={label}>{children}</Rows>
      {list.hasMore && (
        <Button busy={list.loadingMore} onClick={() => void list.more()}>
          {t('history.more')}
        </Button>
      )}
    </>
  );
}

/** Open or closed, and the way to a new one. */
export function ListHead({
  state,
  onState,
  total,
  action,
}: {
  state: ListState;
  onState: (state: ListState) => void;
  total: number | undefined;
  action: ReactNode;
}) {
  const { t } = useI18n();
  const { Views, names } = useKit();
  const name = (id: ListState) => `${t(`hub.${id}`)}${id === state && total !== undefined ? ` ${total}` : ''}`;
  return (
    <div className="hub-line">
      <Views
        label={t('hub.state')}
        value={state}
        options={[
          { id: 'open', label: name('open') },
          { id: 'closed', label: name('closed') },
        ]}
        onChange={(id) => onState(id as ListState)}
      />
      <div className={names.row}>{action}</div>
    </div>
  );
}

/** The first words, what was answered, and a field for an answer. */
export function Talk({
  body,
  talk,
  earlier,
  url,
  comment,
}: {
  body: string;
  talk: Comment[];
  earlier: number;
  url: string;
  comment: ReturnType<typeof useComment>;
}) {
  const { t, ago, dateTime } = useI18n();
  const { Button, Card, Field, Tag, names } = useKit();
  return (
    <>
      <Card>{body.trim() ? <Prose text={body} /> : <p className={names.muted}>{t('hub.no_text')}</p>}</Card>
      {earlier > 0 && (
        <p className={names.muted}>
          {t('hub.earlier', { count: earlier })}{' '}
          <OutLink href={url}>{t('hub.open_page')}</OutLink>
        </p>
      )}
      {talk.map((item, at) => (
        <Card key={`${item.created_at}:${at}`}>
          <p className="hub-by">
            <strong>{item.author}</strong>
            <time className={names.muted} dateTime={item.created_at} title={dateTime(item.created_at)}>
              {ago(item.created_at)}
            </time>
            {item.review && item.review !== 'commented' && (
              <Tag tone={item.review === 'changes_requested' ? 'warning' : 'plain'}>{t(`pull.review_${item.review}`)}</Tag>
            )}
          </p>
          {item.body && <Prose text={item.body} />}
        </Card>
      ))}
      <form
        className={names.stack}
        onSubmit={(event) => {
          event.preventDefault();
          void comment.send();
        }}
      >
        <Field label={t('hub.comment')} hint={t('hub.markdown')}>
          <textarea className={names.input} rows={3} value={comment.words} onChange={(event) => comment.change(event.target.value)} />
        </Field>
        <div className={names.row}>
          <Button type="submit" icon={MessageSquare} busy={comment.busy} disabled={!comment.words.trim()}>
            {t('hub.send_comment')}
          </Button>
        </div>
      </form>
    </>
  );
}
