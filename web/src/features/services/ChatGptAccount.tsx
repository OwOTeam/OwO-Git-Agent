import { LogOut, UserRound } from 'lucide-react';
import { useState } from 'react';
import { useI18n } from '../../i18n';
import { CHATGPT_USAGE, useChatGpt, useChatGptUse, type ChatGptState } from '../../logic/chatgpt';
import { useKindName, usePlans, useWindowName } from '../../logic/plans';
import { useKit } from '../../parts/kit';
import { OutLink } from '../../parts/OutLink';
import { AccountMark } from '../usage/AccountMark';

/** One line in the list of subscriptions. `asking` while the limits are looked up. */
export function ChatGptAccount({ onChanged, asking }: { onChanged: () => Promise<unknown>; asking: boolean }) {
  const { t } = useI18n();
  const { Button, Problem, Tag, names } = useKit();
  const state = useChatGpt(onChanged);
  const [open, setOpen] = useState(false);
  const nameOf = useWindowName();
  const kindOf = useKindName();
  const codex = usePlans().data?.find((plan) => plan.with_chatgpt);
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
  const kind = codex && !asking && kindOf(codex);
  const left = asking ? [] : (codex?.windows ?? []).map((window) => t('plan.left_in', { name: nameOf(window), left: window.left }));
  return (
    <li>
      <AccountMark of="chatgpt" name="ChatGPT" />
      <span className="usage-list__text">
        <span className="usage-list__name">
          <strong>ChatGPT</strong>
          {kind && <Tag>{kind}</Tag>}
          {data.signed_in && !data.plan && <Tag tone="warning">{t('chatgpt.no_plan')}</Tag>}
        </span>
        {left.length > 0 && <span className={names.muted}>{t('chatgpt.left_from', { left: left.join(' · ') })}</span>}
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
          <Left />
          <Used />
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

/** Only Codex is told what is left, so it has to use the same account. */
function Left() {
  const { t, dateTime } = useI18n();
  const { names } = useKit();
  const nameOf = useWindowName();
  const codex = usePlans().data?.find((plan) => plan.agent === 'codex');
  const why = codex?.with_chatgpt
    ? codex.windows.length
      ? 'chatgpt.left_same'
      : 'plan.no_limits'
    : codex?.signed_in && codex.subscription && !codex.gateway
      ? 'chatgpt.left_other'
      : 'chatgpt.left_codex';
  return (
    <section className="plan-facts">
      <h3>{t('chatgpt.left')}</h3>
      {codex?.with_chatgpt && codex.windows.length > 0 && (
        <dl className="facts">
          {codex.windows.map((window) => (
            <div key={`${window.minutes} ${window.scope}`}>
              <dt>{nameOf(window)}</dt>
              <dd>
                {[t('plan.left', { left: window.left }), window.resets_at && t('plan.resets', { time: dateTime(window.resets_at) })]
                  .filter(Boolean)
                  .join(' · ')}
              </dd>
            </div>
          ))}
        </dl>
      )}
      <p className={names.muted}>{t(why)}</p>
    </section>
  );
}

function Used() {
  const { t, number, compact } = useI18n();
  const use = useChatGptUse();
  return (
    <section className="plan-facts">
      <h3>{t('chatgpt.used')}</h3>
      <dl className="facts">
        {(['today', 'week'] as const).map((period) => {
          const sum = use[period];
          const tokens = sum ? sum.input + sum.output : 0;
          return (
            <div key={period}>
              <dt>{t(`chatgpt.used_${period}`)}</dt>
              <dd>
                {!sum
                  ? '…'
                  : sum.requests
                    ? [
                        t('usage.requests', { count: sum.requests, number: number(sum.requests) }),
                        t('usage.tokens', { count: tokens, number: compact(tokens) }),
                      ].join(' · ')
                    : t('chatgpt.unused')}
              </dd>
            </div>
          );
        })}
      </dl>
    </section>
  );
}
