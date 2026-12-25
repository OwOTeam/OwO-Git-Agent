import { X } from 'lucide-react';
import { QuestionBody } from '../../features/QuestionBody';
import { hasPictures } from '../../features/rehearsal/Pictures';
import { useQuestion } from '../../logic/question';
import { useShell, type Notice, type Shell } from '../../logic/shell';
import { useI18n } from '../../i18n';
import { consentWords } from '../../logic/consent';
import { OnTop } from '../../parts/OnTop';
import { MESSAGES } from '../../parts/results';
import { Button, Dialog, IconButton } from './ui';

/** Messages, confirmations and the question before code goes to the cloud. */
export function Notices() {
  const { t } = useI18n();
  const { notices, dismiss, unfold, question, consent } = useShell();
  return (
    <>
      <OnTop>
        {notices.map((toast) => (
          <div
            key={toast.id}
            className={`toast toast--${toast.tone}`}
            role={toast.tone === 'problem' ? 'alert' : 'status'}
            inert={toast.gone}
          >
            <Picture tone={toast.tone} />
            <div className="toast__text">
              <p>{toast.title}</p>
              {toast.detail && (
                <details open={toast.open} onToggle={(event) => unfold(toast, event.currentTarget.open)}>
                  <summary>{t('common.details')}</summary>
                  <pre className="raw">{toast.detail}</pre>
                </details>
              )}
              {toast.action && (
                <Button
                  onClick={() => {
                    toast.action?.run();
                    dismiss(toast.id);
                  }}
                >
                  {toast.action.label}
                </Button>
              )}
            </div>
            <IconButton icon={X} label={t('common.dismiss')} onClick={() => dismiss(toast.id)} />
          </div>
        ))}
      </OnTop>
      {question && (
        // A question that follows another one starts afresh.
        <Asked key={question.id} question={question} />
      )}
      {consent && (
        <Dialog
          title={t(consentWords(consent).title, { project: consent.project.name })}
          size="small"
          onClose={() => consent.answer(null)}
          footer={
            <>
              {consent.agent ? (
                <Button onClick={() => consent.answer(null)}>{t('common.cancel')}</Button>
              ) : (
                <Button onClick={() => consent.answer('local_only')}>{t('consent.local_only')}</Button>
              )}
              <Button tone="primary" onClick={() => consent.answer('allow')}>
                {t('consent.allow')}
              </Button>
            </>
          }
        >
          <p>{t(consentWords(consent).text, { provider: consent.provider })}</p>
          <ul className="bullets">
            {consentWords(consent).lines.map((line) => (
              <li key={line}>{t(line)}</li>
            ))}
          </ul>
        </Dialog>
      )}
    </>
  );
}

function Picture({ tone }: { tone: Notice['tone'] }) {
  const { icon: Icon } = MESSAGES[tone];
  return <Icon size={18} aria-hidden />;
}

function Asked({ question }: { question: NonNullable<Shell['question']> }) {
  const { t } = useI18n();
  const state = useQuestion(question);
  return (
    <Dialog
      title={question.title}
      size={hasPictures(question.forecast?.rehearsal) ? 'wide' : question.forecast ? 'medium' : 'small'}
      stays={question.danger}
      onClose={state.cancel}
      footer={
        <>
          <Button data-focus={question.easy || question.input ? undefined : ''} onClick={state.cancel}>
            {t('common.cancel')}
          </Button>
          <Button
            type="submit"
            form="question"
            tone={question.danger ? 'danger' : 'primary'}
            disabled={!state.ready}
            data-focus={question.easy && !question.input ? '' : undefined}
          >
            {question.confirm}
          </Button>
        </>
      }
    >
      <form
        id="question"
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          state.agree();
        }}
      >
        {question.lines.map((line) => (
          <p key={line}>{line}</p>
        ))}
        {question.items && (
          <ul className="bullets mono">
            {question.items.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        )}
        <QuestionBody question={question} state={state} />
      </form>
    </Dialog>
  );
}
