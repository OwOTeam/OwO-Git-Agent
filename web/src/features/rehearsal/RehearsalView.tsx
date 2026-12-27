import { Check, KeyRound, X } from 'lucide-react';
import type { Traces } from '../../api/taskTypes';
import type { GitOperation, Rehearsal } from '../../api/types';
import { useI18n } from '../../i18n';
import { useKit } from '../../parts/kit';
import { Command } from '../code';
import { Facts, hasPictures, Pictures } from './Pictures';
import '../tasks/tasks.css';
import './rehearsal.css';

interface Props {
  step: {
    id: string;
    operation: GitOperation;
    command: string;
    /** Null if the user does not want to see it. */
    rehearsal: Rehearsal | null;
    allowed: boolean | null;
    /** It ended before the user decided. */
    unanswered: boolean;
  };
  agent: string;
  busy: string | null;
  onAnswer: (allow: boolean) => void;
}

/** What a Git command of an agent will do, and the decision about it. */
export function RehearsalView({ step, agent, busy, onAnswer }: Props) {
  const { t } = useI18n();
  const { Button, Disclose, names } = useKit();
  const { rehearsal, allowed, operation, command } = step;
  const open = allowed === null;
  /** This answer is on its way. */
  const gives = (allow: boolean) => busy === `${step.id} ${allow}`;
  const title = t(open ? 'rehearse.wants' : allowed ? 'rehearse.done' : step.unanswered ? 'rehearse.unanswered' : 'rehearse.refused', {
    agent,
    operation: t(`operation_kind.${operation}`),
  });
  const body = (
    <>
      <pre className={names.raw}>
        <Command text={command} />
      </pre>
      <WhatItDoes rehearsal={rehearsal} operation={operation} live={open} />
    </>
  );
  // What is decided is only of interest if somebody wants to look it up.
  if (!open) return <Disclose summary={title}>{body}</Disclose>;
  return (
    <div className="task__request rehearsal" role="alert">
      <p>
        <strong>{title}</strong>
      </p>
      {body}
      <div className={names.row}>
        <Button kind="primary" icon={Check} busy={gives(true)} disabled={gives(false)} onClick={() => onAnswer(true)}>
          {t('rehearse.go')}
        </Button>
        <Button icon={X} busy={gives(false)} disabled={gives(true)} onClick={() => onAnswer(false)}>
          {t('rehearse.leave')}
        </Button>
      </div>
    </div>
  );
}

/** Secrets first, then what changes. Nothing if the user does not want to see it. */
export function WhatItDoes({ rehearsal, operation, live }: { rehearsal: Rehearsal | null; operation: GitOperation; live: boolean }) {
  if (!rehearsal) return null;
  return (
    <>
      {rehearsal.secrets && <Secrets traces={rehearsal.secrets} />}
      <Facts rehearsal={rehearsal} fetches={operation === 'fetch'} />
      {hasPictures(rehearsal) && <Pictures rehearsal={rehearsal} live={live} />}
    </>
  );
}

/** Where something looks like a secret. The secret itself never comes here. */
function Secrets({ traces }: { traces: Traces }) {
  const { t, number } = useI18n();
  const { Note, names } = useKit();
  const { places, more, failed } = traces;
  return (
    <>
      {failed && <Note>{t('rehearse.secrets_failed')}</Note>}
      {places.length > 0 && (
        <div className="rehearsal__secrets">
          <p className="rehearsal__alarm">
            <KeyRound size={16} aria-hidden /> {t('rehearse.secrets')}
          </p>
          <ul>
            {places.map(({ path, line, kind }, index) => (
              <li key={index}>
                <span className={names.mono}>{path}</span>
                <span className={names.muted}>
                  {[line !== null && t('secrets.line', { number: number(line) }), t(`secrets.kind_${kind}`)].filter(Boolean).join(' · ')}
                </span>
              </li>
            ))}
          </ul>
          {more > 0 && <p className={names.muted}>{t('secrets.more', { number: number(more), count: more })}</p>}
        </div>
      )}
    </>
  );
}
