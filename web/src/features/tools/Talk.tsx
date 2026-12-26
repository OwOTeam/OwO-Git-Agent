import { ChevronUp, ExternalLink } from 'lucide-react';
import { Fragment, useCallback } from 'react';
import type { CardSource, Project, TalkMessage } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENTS } from '../../logic/agents';
import { useOpenTalk, useTalk } from '../../logic/talk';
import { useKit } from '../../parts/kit';
import { Answer } from '../chats/Answer';

/** A conversation as it was. There is nothing to type into. */
export function Talk({ project, source, toWords }: { project: Project; source: CardSource; toWords?: boolean }) {
  const { t, dateTime } = useI18n();
  const { Button, Loading, Problem, names } = useKit();
  const talk = useTalk(project, source, toWords);
  const { open } = useOpenTalk(project);
  const { latest, messages, before, spot } = talk;
  // It was asked by its conversation, and not by the user.
  const ofHelper = source.talk.includes(':');
  const show = useCallback((place: HTMLElement | null) => {
    place?.scrollIntoView({ block: 'start' });
  }, []);
  if (latest.error) return <Problem error={latest.error} onRetry={latest.reload} />;
  if (!latest.data || talk.isLooking) return <Loading />;
  return (
    <>
      <div className="talk-head">
        <p className={names.muted}>
          {AGENTS[source.agent]} · {t('talk.read_only')} · {t('talk.count', { count: latest.data.total })}
        </p>
        {!ofHelper && (
          <Button icon={ExternalLink} onClick={() => void open(source)}>
            {t('talk.go_on')}
          </Button>
        )}
      </div>
      {before > 0 && (
        <Button icon={ChevronUp} busy={talk.busy} onClick={() => void talk.loadEarlier()}>
          {t('talk.earlier', { count: before })}
        </Button>
      )}
      <ol className="talk" aria-label={source.title}>
        {messages.map((message, at) => (
          <Fragment key={before + at}>
            {message.new_file && <li className="talk__seam">{t('talk.new_file')}</li>}
            <li ref={at === spot ? show : undefined} className={`talk__${message.role}`} aria-current={at === spot || undefined}>
              <p className={names.muted}>
                <strong>{message.role === 'user' ? t(ofHelper ? 'talk.asker' : 'talk.you') : AGENTS[source.agent]}</strong>{' '}
                {message.at && dateTime(message.at)}
              </p>
              <Words message={message} />
            </li>
          </Fragment>
        ))}
      </ol>
    </>
  );
}

function Words({ message }: { message: TalkMessage }) {
  const { t } = useI18n();
  const { names } = useKit();
  return (
    <div className="talk__words">
      {message.role === 'user' ? <p className="talk__plain">{message.text}</p> : <Answer text={message.text} />}
      {message.tools.length > 0 && (
        <p className={names.muted}>
          {t('talk.tools')}:{' '}
          {message.tools.map((tool) => (tool.count > 1 ? `${tool.name} ×${tool.count}` : tool.name)).join(', ')}
        </p>
      )}
    </div>
  );
}
