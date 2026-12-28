import { useId, type ReactNode } from 'react';
import { useI18n } from '../i18n';
import { consentWords } from '../logic/consent';
import { useShell } from '../logic/shell';
import { QuestionBody } from '../features/QuestionBody';
import { hasPictures } from '../features/rehearsal/Pictures';
import { useQuestion } from '../logic/question';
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
          footer={
            <>
              <Btn data-focus onClick={() => consent.answer(null)}>
                {t('common.cancel')}
              </Btn>
              {!consent.agent && <Btn onClick={() => consent.answer('local_only')}>{t('consent.local_only')}</Btn>}
              <Btn kind="primary" onClick={() => consent.answer('allow')}>
                {t('consent.allow')}
              </Btn>
            </>
          }
        >
          <p>{t(consentWords(consent).text, { provider: consent.provider })}</p>
          <ul className="bullets">
            {consentWords(consent).lines.map((line) => (
              <li key={line}>{t(line)}</li>
            ))}
          </ul>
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
        kind={question.caution ? 'caution' : question.danger ? 'danger' : 'primary'}
        disabled={!state.ready}
        data-focus={question.easy && !question.input ? '' : undefined}
      >
        {question.confirm}
      </Btn>
    </>
  );
  const form = (
    <form
      className="stack"
      id={id}
      onSubmit={(event) => {
        event.preventDefault();
        state.agree();
      }}
    >
      {body}
    </form>
  );
  return (
    <Window
      title={question.title}
      middle={question.forecast && hasPictures(question.forecast.rehearsal)}
      stays={question.danger || question.caution}
      onClose={state.cancel}
      footer={buttons}
    >
      {form}
    </Window>
  );
}

interface AlertProps {
  title: string;
  stays?: boolean;
  onCancel: () => void;
  footer?: ReactNode;
  children: ReactNode;
}

export function Alert({ title, stays, onCancel, footer, children }: AlertProps) {
  return (
    <Window title={title} stays={stays} onClose={onCancel} footer={footer}>
      {children}
    </Window>
  );
}
