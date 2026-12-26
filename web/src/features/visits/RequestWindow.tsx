import { Check, TriangleAlert } from 'lucide-react';
import type { GitRequest } from '../../api/requests';
import { useI18n } from '../../i18n';
import { useRequest, useRequestWords } from '../../logic/requests';
import { useKit } from '../../parts/kit';
import { WhatItDoes } from '../rehearsal/RehearsalView';
import './visits.css';

/**
 * An agent outside of this program wants a Git command, and this program would
 * carry it out, or the agent itself if a hook holds the command. Closing the
 * window decides nothing: the agent goes on waiting.
 */
export function RequestWindow({ id, onClose }: { id: string; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Field, Loading, Note, Window, names } = useKit();
  const { title } = useRequestWords();
  const state = useRequest(id, onClose);
  const { request, busy, working } = state;
  if (!request) return null;
  const { warnings } = request;
  return (
    <Window
      title={title(request)}
      stays
      onClose={onClose}
      footer={
        working ? (
          <Button onClick={onClose}>{t('common.close')}</Button>
        ) : (
          <>
            {!request.held && (
              <Button kind="quiet" busy={busy === 'never'} disabled={busy !== null} onClick={() => void state.decide('never')}>
                {t('request.never')}
              </Button>
            )}
            <Button first busy={busy === 'no'} disabled={busy !== null} onClick={() => void state.decide('no')}>
              {t('request.no')}
            </Button>
            <Button
              kind={warnings.some(isFinal) ? 'caution' : 'primary'}
              icon={Check}
              busy={busy === 'agree'}
              disabled={busy !== null || !state.ready}
              onClick={() => void state.decide('agree')}
            >
              {t(actionOf(request), { operation: t(`operation_kind.${request.operation}`) })}
            </Button>
          </>
        )
      }
    >
      <p className="request__where">
        <strong>{request.project_name}</strong>
        {request.branch && <span className={names.mono}>{request.branch}</span>}
        {request.tree && <span className={names.muted}>{t('request.tree', { tree: request.tree })}</span>}
        {request.folder && <span className={names.muted}>{t('request.folder', { folder: request.folder })}</span>}
      </p>
      {request.changed && !working && <Note>{t('request.changed')}</Note>}
      {working ? (
        <Loading label={t('request.working')} />
      ) : (
        <p className={names.muted} role="timer">
          <Left seconds={state.left} />
        </p>
      )}
      <pre className={`${names.raw} request__command`}>{request.command}</pre>
      {(warnings.length > 0 || request.others) && (
        <ul className="request__warnings">
          {warnings.map((warning) => (
            <li key={warning} data-final={isFinal(warning) || undefined}>
              <TriangleAlert size={16} aria-hidden /> {t(`request.warn_${warning}`)}
            </li>
          ))}
          {request.others && (
            <li>
              <TriangleAlert size={16} aria-hidden /> {t('request.others')}
            </li>
          )}
        </ul>
      )}
      <WhatItDoes rehearsal={request.rehearsal} operation={request.operation} live={!working} />
      {request.unseen.length > 0 && (
        <section aria-label={t('request.unseen')}>
          <p>{t('request.unseen')}</p>
          <pre className={`${names.raw} request__command`}>{request.unseen.join('\n')}</pre>
        </section>
      )}
      {!working && (
        <Field label={t('request.reason')} hint={t('request.reason_hint')}>
          <input className={names.input} maxLength={500} value={state.reason} onChange={(event) => state.setReason(event.target.value)} />
        </Field>
      )}
      <p className={names.muted}>{t(request.held ? 'request.scope_held' : 'request.scope')}</p>
    </Window>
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
