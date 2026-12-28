import { Check, Shield, TriangleAlert, X } from 'lucide-react';
import type { GitRequest, RequestPart } from '../../api/requests';
import { useI18n } from '../../i18n';
import { mayDecideRead } from '../../lib/agentRequests';
import { estimatedTalkTokens } from '../../lib/talkAskWords';
import { AGENT_NAMES } from '../../logic/agents';
import { useRequest, useRequestWords } from '../../logic/requests';
import { CloseButton } from '../../parts/CloseButton';
import { useKit } from '../../parts/kit';
import { Command } from '../code';
import { WhatItDoes } from '../rehearsal/RehearsalView';
import { AskText } from './AskText';
import './visits.css';

/**
 * The agent is waiting for permission to read, ask a question or run a command.
 * Closing the window decides nothing: the agent goes on waiting.
 */
export function RequestWindow({ id, onClose }: { id: string; onClose: () => void }) {
  const wordsOf = useI18n();
  const { t } = wordsOf;
  const { Button, Field, Loading, Note, Window, names } = useKit();
  const { title } = useRequestWords();
  const state = useRequest(id, onClose);
  const { request, busy, working } = state;
  if (!request) return null;
  if ('agents' in request) {
    const { ask, talk, above } = request;
    const length = ask ? estimatedTalkTokens(ask.talk_tokens, wordsOf) : null;
    const conversation = !!(talk || ask);
    const other = conversation ? 'project' : 'local_only';
    const allow = conversation ? 'once' : 'allow';
    const lasting = mayDecideRead(request, other);
    const choices: (typeof allow | typeof other)[] = !lasting ? [allow] : conversation ? [allow, other] : [other, allow];
    const primary = conversation && lasting ? other : allow;
    const words = {
      project: 'sharing.project',
      local_only: 'consent.local_only',
      once: lasting ? 'sharing.only_once' : 'looked.once',
      allow: 'consent.allow',
    } as const;
    return (
      <Window
        title={t(ask ? 'talk_asks.title' : talk ? 'sharing.title' : 'consent.title', { project: request.project_name })}
        describedBy="read-consent-where"
        stays
        onClose={onClose}
        footer={
          <>
            <Button first icon={X} busy={busy === 'no'} disabled={busy !== null} onClick={() => void state.decideRead('no')}>
              {t(conversation ? 'sources.refuse' : 'consent.no')}
            </Button>
            {choices.map((choice) => (
              <Button
                key={choice}
                kind={choice === primary ? 'primary' : undefined}
                icon={choice === other ? Shield : undefined}
                busy={busy === choice}
                disabled={busy !== null || !state.ready || !mayDecideRead(request, choice)}
                onClick={() => void state.decideRead(choice)}
              >
                {t(words[choice])}
              </Button>
            ))}
          </>
        }
      >
        <div className={names.stack}>
          <p id="read-consent-where" className="request__where">
            {request.agents.map((agent) => <strong key={agent ?? ''}><bdi>{agent ?? t('visits.nameless')}</bdi></strong>)}
          </p>
          <p className={names.muted}>{t('consent.unverified')}</p>
          {talk ? (
            <>
              <p className="request__where">
                <span>{t(ask ? 'talk_asks.target' : 'sharing.target', { agent: AGENT_NAMES[talk.agent] })}</span>
                {talk.title && <strong><bdi data-copyable>{talk.title}</bdi></strong>}
                <bdi className={names.mono}>{talk.id}</bdi>
              </p>
              {ask ? (
                <>
                  <AskText label={t('talk_asks.question')} text={ask.question} />
                  <p>{t(`talk_asks.payer_${ask.payer}${length === null ? '_no_length' : ''}`, {
                    agent: AGENT_NAMES[talk.agent],
                    tokens: length ?? '',
                  })}</p>
                </>
              ) : <p>{t('sharing.sent')}</p>}
              {lasting && <p className={names.muted}>{t('sharing.will_allow')}</p>}
              {lasting && above && <p className={names.muted}>{t('sharing.above')}</p>}
            </>
          ) : !conversation && <p>{t('consent.cloud')}</p>}
          <p className={names.muted} role="timer"><Left seconds={state.left} /></p>
        </div>
      </Window>
    );
  }
  const { warnings } = request;
  return (
    <Window
      title={title(request)}
      stays
      onClose={onClose}
      footer={
        working ? (
          <CloseButton label={t('common.close')} onClick={onClose} />
        ) : (
          <>
            {!request.held && (
              <Button kind="quiet" busy={busy === 'never'} disabled={busy !== null} onClick={() => void state.decide('never')}>
                {t('request.never')}
              </Button>
            )}
            <Button first icon={X} busy={busy === 'no'} disabled={busy !== null} onClick={() => void state.decide('no')}>
              {t('request.no')}
            </Button>
            <Button
              kind={warnings.some(isFinal) ? 'remove' : 'primary'}
              icon={Check}
              busy={busy === 'agree'}
              disabled={busy !== null || !state.ready}
              onClick={() => void state.decide('agree')}
            >
              <span className={warnings.some(isFinal) ? 'request__loss' : undefined}>{t(actionOf(request), { operation: t(`operation_kind.${request.operation}`) })}</span>
            </Button>
          </>
        )
      }
    >
      <Where part={request} />
      {request.changed && !working && <Note>{t('request.changed')}</Note>}
      {working ? (
        <Loading label={t('request.working')} />
      ) : (
        <p className={names.muted} role="timer">
          <Left seconds={state.left} />
        </p>
      )}
      <pre className={`${names.raw} request__command`}>
        <Command text={request.command} />
      </pre>
      {(warnings.length > 0 || request.others || request.lost) && (
        <ul className="request__warnings">
          {warnings.map((warning) => (
            <li key={warning} data-final={isFinal(warning) || undefined}>
              <TriangleAlert size={16} aria-hidden /> {t(`request.warn_${warning}`)}
            </li>
          ))}
          {request.lost && (
            <li>
              <TriangleAlert size={16} aria-hidden /> {t('request.lost')}
            </li>
          )}
          {request.others && (
            <li>
              <TriangleAlert size={16} aria-hidden /> {t('request.others')}
            </li>
          )}
        </ul>
      )}
      <Shown part={request} live={!working} />
      {request.also.map((part, index) => (
        <section key={index} className="request__also" aria-label={t('request.also', { project: part.project_name })}>
          <p>{t('request.also', { project: part.project_name })}</p>
          <Where part={part} />
          <pre className={`${names.raw} request__command`}>
            <Command text={part.command} />
          </pre>
          <Shown part={part} live={!working} />
        </section>
      ))}
      {!working && (
        <Field label={t('request.reason')} hint={t('request.reason_hint')}>
          <input className={names.input} maxLength={500} value={state.reason} onChange={(event) => state.setReason(event.target.value)} />
        </Field>
      )}
      <p className={names.muted}>{t(request.held ? 'request.scope_held' : 'request.scope')}</p>
    </Window>
  );
}

function Where({ part }: { part: RequestPart }) {
  const { t } = useI18n();
  const { names } = useKit();
  return (
    <p className="request__where">
      <strong>{part.project_name}</strong>
      {part.branch && <span className={names.mono}>{part.branch}</span>}
      {part.tree && <span className={names.muted}>{t('request.tree', { tree: part.tree })}</span>}
      {part.folder && <span className={names.muted}>{t('request.folder', { folder: part.folder })}</span>}
    </p>
  );
}

/** What it does there, why nobody can say that, and what comes afterwards. */
function Shown({ part, live }: { part: RequestPart; live: boolean }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { rehearsal, trouble, unseen, operation } = part;
  return (
    <>
      <WhatItDoes rehearsal={rehearsal} operation={operation} live={live} />
      {trouble && (
        <div>
          <p>{t('request.trouble', { why: t(`error.${trouble.code}`) })}</p>
          {trouble.detail && <pre className={names.raw}>{trouble.detail}</pre>}
        </div>
      )}
      {unseen.length > 0 && (
        <section aria-label={t('request.unseen')}>
          <p>{t('request.unseen')}</p>
          <pre className={`${names.raw} request__command`}>
            <Command text={unseen.join('\n')} />
          </pre>
        </section>
      )}
    </>
  );
}

/** What cannot be brought back from here. */
const isFinal = (warning: GitRequest['warnings'][number]) => warning === 'overwrites' || warning === 'deletes_there' || warning === 'final';

/** The button says what it does, not only "yes". */
function actionOf({ warnings }: GitRequest) {
  if (warnings.includes('overwrites')) return 'request.go_overwrite';
  if (warnings.includes('deletes_there')) return 'request.go_delete';
  return 'request.go';
}

function Left({ seconds }: { seconds: number }) {
  const { t, number } = useI18n();
  if (seconds < 60) return t('request.left_seconds', { count: seconds, number: number(seconds) });
  const minutes = Math.floor(seconds / 60);
  return t('request.left_minutes', { count: minutes, number: number(minutes) });
}
