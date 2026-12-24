import { CheckCircle2, TriangleAlert, X } from 'lucide-react';
import { useShell } from '../../logic/shell';
import { useI18n } from '../../i18n';
import { Button, Dialog, IconButton } from './ui';

/** Messages, confirmations and the question before code goes to the cloud. */
export function Notices() {
  const { t } = useI18n();
  const { notices, dismiss, question, consent } = useShell();
  return (
    <>
      <div className="toasts">
        {notices.map((toast) => (
          <div key={toast.id} className={`toast toast--${toast.tone}`} role={toast.tone === 'problem' ? 'alert' : 'status'}>
            {toast.tone === 'ok' ? <CheckCircle2 size={18} aria-hidden /> : <TriangleAlert size={18} aria-hidden />}
            <div className="toast__text">
              <p>{toast.title}</p>
              {toast.detail && (
                <details>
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
      </div>
      {question && (
        <Dialog
          title={question.title}
          size="small"
          onClose={() => question.answer(false)}
          footer={
            <>
              <Button data-focus onClick={() => question.answer(false)}>
                {t('common.cancel')}
              </Button>
              <Button tone={question.danger ? 'danger' : 'primary'} onClick={() => question.answer(true)}>
                {question.confirm}
              </Button>
            </>
          }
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
        </Dialog>
      )}
      {consent && (
        <Dialog
          title={t('consent.title', { project: consent.project.name })}
          size="small"
          onClose={() => consent.answer(null)}
          footer={
            <>
              <Button onClick={() => consent.answer('local_only')}>{t('consent.local_only')}</Button>
              <Button tone="primary" onClick={() => consent.answer('allow')}>
                {t('consent.allow')}
              </Button>
            </>
          }
        >
          <p>{t('consent.text', { provider: consent.provider })}</p>
          <ul className="bullets">
            <li>{t('consent.sent')}</li>
            <li>{t('consent.withheld')}</li>
            <li>{t('consent.change')}</li>
          </ul>
        </Dialog>
      )}
    </>
  );
}
