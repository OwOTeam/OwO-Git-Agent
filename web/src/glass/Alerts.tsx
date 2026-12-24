import { useEffect, useId, useRef, type ReactNode } from 'react';
import { useI18n } from '../i18n';
import { useShell } from '../logic/shell';
import { Btn } from './kit';

/** Questions that have to be answered first, in the middle of the window. */
export function Alerts() {
  const { t } = useI18n();
  const { question, consent } = useShell();
  return (
    <>
      {question && (
        <Alert title={question.title} onCancel={() => question.answer(false)}>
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
          <div className="choices">
            <Btn data-focus onClick={() => question.answer(false)}>
              {t('common.cancel')}
            </Btn>
            <Btn kind={question.danger ? 'danger' : 'primary'} onClick={() => question.answer(true)}>
              {question.confirm}
            </Btn>
          </div>
        </Alert>
      )}
      {consent && (
        <Alert title={t('consent.title', { project: consent.project.name })} onCancel={() => consent.answer(null)}>
          <p>{t('consent.text', { provider: consent.provider })}</p>
          <ul className="bullets">
            <li>{t('consent.sent')}</li>
            <li>{t('consent.withheld')}</li>
            <li>{t('consent.change')}</li>
          </ul>
          <div className="choices">
            <Btn data-focus onClick={() => consent.answer(null)}>
              {t('common.cancel')}
            </Btn>
            <Btn onClick={() => consent.answer('local_only')}>{t('consent.local_only')}</Btn>
            <Btn kind="primary" onClick={() => consent.answer('allow')}>
              {t('consent.allow')}
            </Btn>
          </div>
        </Alert>
      )}
    </>
  );
}

export function Alert({ title, onCancel, children }: { title: string; onCancel: () => void; children: ReactNode }) {
  const element = useRef<HTMLDialogElement>(null);
  const heading = useId();
  useEffect(() => {
    const dialog = element.current!;
    const before = document.activeElement;
    if (!dialog.open) dialog.showModal();
    // The safe answer has the focus, so that Return cannot do harm.
    dialog.querySelector<HTMLElement>('[data-focus]')?.focus();
    return () => {
      dialog.close();
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  return (
    <dialog
      ref={element}
      className="alert glass thick raised"
      aria-labelledby={heading}
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
    >
      <div>
        <h2 id={heading}>{title}</h2>
        {children}
      </div>
    </dialog>
  );
}
