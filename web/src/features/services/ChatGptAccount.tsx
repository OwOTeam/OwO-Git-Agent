import { LogOut, UserRound } from 'lucide-react';
import { useState } from 'react';
import { useI18n } from '../../i18n';
import { CHATGPT_USAGE, useChatGpt, type ChatGptState } from '../../logic/chatgpt';
import { useKit } from '../../parts/kit';
import { OutLink } from '../../parts/OutLink';

/** One line in the list of subscriptions. */
export function ChatGptAccount({ onChanged }: { onChanged: () => Promise<unknown> }) {
  const { t } = useI18n();
  const { Button, Problem, Tag, names } = useKit();
  const state = useChatGpt(onChanged);
  const [open, setOpen] = useState(false);
  const { data, error, reload } = state.account;
  if (!data) return error ? (
    <li>
      <Problem error={error} onRetry={reload} />
    </li>
  ) : null;
  const about = !data.signed_in
    ? t('chatgpt.signed_out_text')
    : data.plan
      ? [data.email, data.model].filter(Boolean).join(' · ')
      : t('error.chatgpt_declined');
  return (
    <li>
      <span className="usage-list__text">
        <span className="usage-list__name">
          <strong>ChatGPT</strong>
          {data.signed_in && !data.plan && <Tag tone="warning">{t('chatgpt.no_plan')}</Tag>}
        </span>
        <span className={names.muted}>{about}</span>
      </span>
      <Button label={t('services.set_up_one', { name: 'ChatGPT' })} onClick={() => setOpen(true)}>
        {t(data.signed_in ? 'services.set_up' : 'chatgpt.sign_in_short')}
      </Button>
      {open && <ChatGptWindow state={state} onClose={() => setOpen(false)} />}
    </li>
  );
}

function ChatGptWindow({ state, onClose }: { state: ChatGptState; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Field, Loading, Note, Window, names } = useKit();
  const { account, busy, models } = state;
  const data = account.data!;
  return (
    <Window title="ChatGPT" stays={Boolean(data.url)} onClose={onClose}>
      <p>{t('chatgpt.text')}</p>
      {data.error && !data.url && (
        <div role="alert">
          <Note>{t(`error.${data.error}`)}</Note>
        </div>
      )}
      {data.url ? (
        <>
          <Loading label={t('chatgpt.waiting')} />
          <div className={names.row}>
            <OutLink href={data.url}>{t('chatgpt.open_page')}</OutLink>
            <Button onClick={() => void state.cancel()}>{t('common.cancel')}</Button>
          </div>
        </>
      ) : data.signed_in && data.plan ? (
        <>
          <p className={names.muted}>{t('chatgpt.signed_in', { email: data.email ?? 'ChatGPT' })}</p>
          <Field label={t('models.model')}>
            <select
              className={names.input}
              value={data.model}
              disabled={busy === 'model'}
              onChange={(event) => void state.choose(event.target.value)}
            >
              {[...new Set([data.model, ...(models.data ?? [])])].filter(Boolean).map((model) => (
                <option key={model}>{model}</option>
              ))}
            </select>
          </Field>
          <p className={names.muted}>
            {t('chatgpt.limits')} <OutLink href={CHATGPT_USAGE}>{t('chatgpt.usage')}</OutLink>
          </p>
          <div className={names.row}>
            <Button icon={LogOut} busy={busy === 'sign-out'} onClick={() => void state.signOut()}>
              {t('chatgpt.sign_out')}
            </Button>
            <Button icon={UserRound} busy={busy === 'sign-in'} onClick={() => void state.signIn(true)}>
              {t('chatgpt.other')}
            </Button>
          </div>
        </>
      ) : (
        <div className={names.row}>
          <Button kind="primary" busy={busy === 'sign-in'} onClick={() => void state.signIn(false)}>
            {t('chatgpt.sign_in')}
          </Button>
          {data.email && (
            <Button busy={busy === 'sign-in'} onClick={() => void state.signIn(true)}>
              {t('chatgpt.other')}
            </Button>
          )}
        </div>
      )}
    </Window>
  );
}
