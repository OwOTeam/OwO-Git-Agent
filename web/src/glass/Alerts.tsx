import { useId, type ReactNode } from 'react';
import { useI18n } from '../i18n';
import { consentWords } from '../logic/consent';
import { useShell } from '../logic/shell';
import { QuestionBody } from '../features/QuestionBody';
import { hasPictures } from '../features/rehearsal/Pictures';
import { useQuestion } from '../logic/question';
import { useModal } from '../parts/useModal';
import type { Shell } from '../logic/shell';
import { Btn } from './kit';
import { Window } from './Window';

/** Questions that have to be answered first, in the middle of the window. */
export function Alerts() {
  const { t } = useI18n();
  const { question, consent } = useShell();
  return (
    <>
      {question && (
        // A question that follows another one starts afresh.
        <Asked key={question.id} question={question} />
      )}
      {consent && (
        <Alert
          key={consent.id}
          title={t(consentWords(consent).title, { project: consent.project.name })}
          onCancel={() => consent.answer(null)}
        >
          <p>{t(consentWords(consent).text, { provider: consent.provider })}</p>
          <ul className="bullets">
            {consentWords(consent).lines.map((line) => (
              <li key={line}>{t(line)}</li>
            ))}
          </ul>
          <div className="choices">
            <Btn data-focus onClick={() => consent.answer(null)}>
              {t('common.cancel')}
            </Btn>
            {!consent.agent && <Btn onClick={() => consent.answer('local_only')}>{t('consent.local_only')}</Btn>}
            <Btn kind="primary" onClick={() => consent.answer('allow')}>
              {t('consent.allow')}
            </Btn>
          </div>
        </Alert>
      )}
    </>
  );
}

function Asked({ question }: { question: NonNullable<Shell['question']> }) {
  const { t } = useI18n();
  const id = useId();
  const state = useQuestion(question);
  const body = (
    <>
      {question.lines.map((line) => (
        <p key={line}>{line}</p>
      ))}
      {question.items && (
        <ul className="raw">
          {question.items.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      )}
      <QuestionBody question={question} state={state} />
    </>
  );
  const buttons = (
    <>
      <Btn data-focus={question.easy || question.input ? undefined : ''} onClick={state.cancel}>
        {t('common.cancel')}
      </Btn>
      <Btn
        type="submit"
        form={id}
        kind={question.danger ? 'danger' : 'primary'}
        disabled={!state.ready}
        data-focus={question.easy && !question.input ? '' : undefined}
      >
        {question.confirm}
      </Btn>
    </>
  );
  const form = (more?: ReactNode) => (
    <form
      id={id}
      onSubmit={(event) => {
        event.preventDefault();
        state.agree();
      }}
    >
      {body}
      {more}
    </form>
  );
  // A preview can be long, and the buttons have to stay in sight.
  if (question.forecast)
    return (
      <Window
        title={question.title}
        middle={hasPictures(question.forecast.rehearsal)}
        stays={question.danger}
        onClose={state.cancel}
        footer={buttons}
      >
        {form()}
      </Window>
    );
  return (
    <Alert title={question.title} stays={question.danger} onCancel={state.cancel}>
      {form(<div className="choices">{buttons}</div>)}
    </Alert>
  );
}

interface AlertProps {
  title: string;
  stays?: boolean;
  onCancel: () => void;
  children: ReactNode;
}

export function Alert({ title, stays, onCancel, children }: AlertProps) {
  const heading = useId();
  // The safe answer has the focus, so that Return cannot do harm.
  const modal = useModal({ onClose: onCancel, stays, saves: true });
  return (
    <dialog {...modal} className="alert glass thick raised" aria-labelledby={heading}>
      <div>
        <h2 id={heading}>{title}</h2>
        {children}
      </div>
    </dialog>
  );
}
