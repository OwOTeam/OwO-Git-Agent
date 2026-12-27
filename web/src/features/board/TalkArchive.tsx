import { ArchiveRestore } from 'lucide-react';
import { CodeText } from '../code';
import type { ArchivedTalk } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENTS } from '../../logic/agents';
import type { BoardState } from '../../logic/board';
import { talkName } from '../../logic/cardWords';
import type { Conversations } from '../../logic/conversations';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import './talks.css';

/** So many fit on a screen. With more, somebody wants to search. */
const FEW = 6;

/** Below the conversations: those that are put away. They can be read and taken out, but not deleted. */
export function TalkArchive({ state, talks }: { state: BoardState; talks: Conversations }) {
  const { t } = useI18n();
  const { Disclose, Loading, Problem, names } = useKit();
  const { archive, view } = talks;
  const { list, shown } = archive;
  const name = t('talks.archive');
  if (!view?.archived) return null;
  return (
    <section className="talk-archive" aria-label={name}>
      <Disclose summary={`${name} ${view.archived}`} onOpen={archive.look}>
        <div className="talk-archive__inside">
          <p className={names.muted}>{t('talks.archive_text')}</p>
          {(list.data?.length ?? 0) > FEW && (
            <input
              type="search"
              className={names.input}
              value={archive.typed}
              placeholder={t('talks.archive_find')}
              aria-label={t('talks.archive_find')}
              onChange={(event) => archive.type(event.target.value)}
            />
          )}
          {!shown && (list.error ? <Problem error={list.error} onRetry={list.reload} /> : <Loading />)}
          {shown?.length === 0 && <p className={names.muted}>{t('talks.archive_no_hits')}</p>}
          <Gliding className="trash" aria-label={name}>
            {shown?.map((one) => (
              <Line key={one.talk} one={one} state={state} talks={talks} />
            ))}
          </Gliding>
        </div>
      </Disclose>
    </section>
  );
}

function Line({ one, state, talks }: { one: ArchivedTalk; state: BoardState; talks: Conversations }) {
  const { t, ago } = useI18n();
  const { Button, names } = useKit();
  const { agent, talk: id, title, opening, at, by } = one;
  const name = talkName(one, t);
  return (
    <li>
      <span className="trash__text">
        <button type="button" className="archived-talk" onClick={() => state.parts.open({ agent, id })}>
          <CodeText text={name} inline />
        </button>
        {opening && opening !== title && <span><CodeText text={opening} /></span>}
        <span className={names.muted}>{[AGENTS[agent], ago(at), t(`talks.archive_by_${by}`)].join(' · ')}</span>
      </span>
      <Button
        kind="quiet"
        icon={ArchiveRestore}
        label={t('talks.archive_take', { title: name })}
        disabled={talks.archive.busy}
        onClick={() => void talks.archive.put({ id, title }, false)}
      >
        {t('chats.unarchive')}
      </Button>
    </li>
  );
}
