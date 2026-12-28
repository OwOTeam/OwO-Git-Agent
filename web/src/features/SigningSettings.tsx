import { BadgeCheck, Check, Copy, KeyRound, LogIn, LogOut, Plus, Trash2, TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { useI18n } from '../i18n';
import { useCopy } from '../logic/copy';
import { useGitHubSettingsTarget, usePublicKey, useSigning, type SigningSettings as State } from '../logic/signing';
import { useKit } from '../parts/kit';
import { LinkButton, OutLink } from '../parts/OutLink';
import { Tick } from '../parts/Tick';
import { KeySteps, MissingTool, TokenSteps } from './GitHubSetup';

/** Where a permission that was given to `gh` can be taken back. */
const PERMISSIONS = 'https://github.com/settings/applications';

/** One key, two switches and one account: everything for a green label. */
export function SigningSettings() {
  const { Loading, Problem } = useKit();
  const state = useSigning();
  const { signing } = state;
  const githubTarget = useGitHubSettingsTarget(Boolean(signing.data && (state.github.data || state.github.error)));
  if (signing.error && !signing.data) return <Problem error={signing.error} onRetry={signing.reload} />;
  if (!signing.data) return <Loading />;
  return (
    <>
      <Defaults state={state} />
      <Keys state={state} />
      <div ref={githubTarget} data-github-signing tabIndex={-1} role="region" aria-label="GitHub">
        <Account state={state} />
      </div>
    </>
  );
}

function Defaults({ state }: { state: State }) {
  const { t } = useI18n();
  const { Card, Choice, Note, names } = useKit();
  const { sign_commits, sign_tags, ready, format } = state.signing.data!;
  const usable = Boolean(state.key?.usable);
  const flag = (label: string, checked: boolean, change: (on: boolean) => void) => (
    <Choice label={label}>
      <Tick
        type="checkbox"
        role="switch"
        className="switch"
        aria-label={label}
        checked={checked}
        busy={state.busy !== null}
        disabled={!usable}
        onChange={(event) => change(event.target.checked)}
      />
    </Choice>
  );
  return (
    <Card title={t('signing.defaults')}>
      <p className={names.muted}>{t('signing.intro')}</p>
      {flag(t('signing.commits'), sign_commits, state.signCommits)}
      {flag(t('signing.tags'), sign_tags, state.signTags)}
      {format !== 'openpgp' && <Note>{t('signing.other_format', { format })}</Note>}
      {usable && sign_commits && !sign_tags && <Note>{t('signing.tags_forgotten')}</Note>}
      {!ready && <Note>{t('signing.not_ready')}</Note>}
    </Card>
  );
}

function Keys({ state }: { state: State }) {
  const { t, dateTime } = useI18n();
  const { Button, Card, Disclose, Field, Note, Tag, names } = useKit();
  const { gpg, keys, key } = state.signing.data!;
  if (!gpg) {
    return (
      <Card title={t('signing.key')}>
        <Note>{t('error.gpg_not_found')}</Note>
      </Card>
    );
  }
  const form = (
    <form
      className={names.stack}
      onSubmit={(event) => {
        event.preventDefault();
        void state.create();
      }}
    >
      <Field label={t('signing.name')}>
        <input className={names.input} value={state.name} onChange={(event) => state.change({ name: event.target.value })} />
      </Field>
      <Field label={t('signing.email')} hint={t('signing.email_hint')}>
        <input
          className={names.input}
          type="email"
          value={state.email}
          onChange={(event) => state.change({ email: event.target.value })}
        />
      </Field>
      <label className={names.check}>
        <input
          type="checkbox"
          checked={state.passphrase}
          onChange={(event) => state.change({ passphrase: event.target.checked })}
        />
        {t('signing.passphrase')}
      </label>
      <p className={names.muted}>{t(state.passphrase ? 'signing.passphrase_hint' : 'signing.no_passphrase_hint')}</p>
      <div className={names.row}>
        <Button type="submit" icon={KeyRound} busy={state.busy === 'create'} disabled={!state.canCreate}>
          {t('signing.create')}
        </Button>
      </div>
    </form>
  );
  return (
    <Card title={t('signing.key')}>
      {keys.length === 0 ? (
        <>
          <p>{t('signing.no_key')}</p>
          {form}
        </>
      ) : (
        <>
          <ul className="keys" aria-label={t('signing.key')}>
            {keys.map((item) => (
              <li key={item.fingerprint}>
                <label className={names.check}>
                  <Tick
                    type="radio"
                    name="signing-key"
                    checked={item.fingerprint === key}
                    busy={state.busy !== null}
                    disabled={!item.usable}
                    onChange={() => state.choose(item.fingerprint)}
                  />
                  <span className="keys__text">
                    <span>{item.users.map((user) => `${user.name} <${user.email}>`).join(', ')}</span>
                    <span className={names.muted}>
                      <span className={names.mono}>{item.fingerprint.slice(-16)}</span> · {item.algorithm} ·{' '}
                      {item.expires_at ? t('signing.expires', { date: dateTime(item.expires_at) }) : t('signing.no_expiry')}
                    </span>
                  </span>
                </label>
                {!item.usable && <Tag tone="warning">{t('signing.unusable')}</Tag>}
                {state.keyOnGitHub(item) && (
                  <Tag icon={Check}>
                    {t('signing.on_github')}
                  </Tag>
                )}
              </li>
            ))}
          </ul>
          <Disclose summary={t('signing.another')}>{form}</Disclose>
        </>
      )}
    </Card>
  );
}

/** Signing in to GitHub, and what is known about the account. */
export function Account({ state }: { state: State }) {
  const { t, explain } = useI18n();
  const copy = useCopy();
  const { Button, Card, Disclose, Field, Loading, Note, Problem, Tag, names } = useKit();
  const [token, setToken] = useState('');
  const { github, key, busy } = state;
  const data = github.data;
  if (!data) {
    return (
      <Card title="GitHub">
        {github.error ? <Problem error={github.error} onRetry={github.reload} /> : <Loading />}
      </Card>
    );
  }
  const { account, login } = data;
  const failure = data.error ?? data.login_error;
  const tokenForm = (
    <Disclose summary={t('github.use_token')}>
      <form
        className={names.stack}
        onSubmit={(event) => {
          event.preventDefault();
          void state.saveToken(token).then((done) => done && setToken(''));
        }}
      >
        <TokenSteps>
          <Field label={t('github.token')} hint={t('github.token_hint')}>
            <input
              className={names.input}
              type="password"
              autoComplete="off"
              value={token}
              onChange={(event) => setToken(event.target.value)}
            />
          </Field>
          <div className={names.row}>
            <Button type="submit" busy={busy === 'token'} disabled={!token.trim()}>
              {t('common.save')}
            </Button>
          </div>
        </TokenSteps>
      </form>
    </Disclose>
  );
  if (login) {
    return (
      <Card title="GitHub">
        <div className={names.stack} role="status">
          <p>{t('github.enter_code')}</p>
          <p className="login-code">{login.code}</p>
          <div className={names.row}>
            <LinkButton href={login.url}>{t('github.open_page')}</LinkButton>
            <Button icon={Copy} onClick={() => void copy(login.code)}>
              {t('github.copy_code')}
            </Button>
            <Button kind="quiet" busy={busy === 'cancel'} onClick={state.cancelSignIn}>
              {t('common.cancel')}
            </Button>
          </div>
          <Loading label={t('github.waiting')} />
        </div>
      </Card>
    );
  }
  const signIn = (text: string) =>
    data.gh_installed ? (
      <div className={names.row}>
        <Button icon={LogIn} busy={busy === 'login'} onClick={state.signIn}>
          {text}
        </Button>
      </div>
    ) : (
      <MissingTool system={data.system} busy={busy === 'look'} onLook={state.lookAgain} />
    );
  // Also for a sign-in that GitHub no longer accepts.
  const signOut = data.source && {
    gh: (
      <Button kind="quiet" icon={LogOut} busy={busy === 'sign-out'} onClick={() => void state.signOut()}>
        {t('github.log_out')}
      </Button>
    ),
    token: (
      <Button kind="remove" icon={Trash2} busy={busy === 'forget'} onClick={() => void state.forgetToken()}>
        {t('github.sign_out')}
      </Button>
    ),
  }[data.source];
  return (
    <Card title="GitHub">
      {failure && (
        <Note>
          {t(`error.${failure}`)}
        </Note>
      )}
      {!account && (
        <>
          {state.signedOut && (
            <p role="status">
              {t('github.logged_out')} <OutLink href={PERMISSIONS}>{t('github.permissions_page')}</OutLink>
            </p>
          )}
          <p>{t('github.intro')}</p>
          {signOut}
          {signIn(t('github.sign_in'))}
          {tokenForm}
        </>
      )}
      {account && (
        <>
          <p className={names.row}>
            {t('github.signed_in', { account: account.login })}
            {signOut}
          </p>
          {account.manages_keys === false && (
            <>
              <Note>{t('error.github_permission_missing')}</Note>
              {data.source === 'token' ? tokenForm : signIn(t('github.allow'))}
            </>
          )}
          {key && account.manages_keys !== false && !state.onGitHub && (
            <>
              <Note>{t('github.key_missing')}</Note>
              <div className={names.row}>
                <Button icon={Plus} busy={busy === 'send'} onClick={state.sendKey}>
                  {t('github.send')}
                </Button>
              </div>
            </>
          )}
          {state.onGitHub && state.emailMatches && (
            <p className={names.row}>
              <Tag tone="good" icon={BadgeCheck}>
                {t('signature.verified')}
              </Tag>
              {t('github.ready')}
            </p>
          )}
          {state.onGitHub && !state.emailMatches && (
            <Note>
              <TriangleAlert size={16} aria-hidden />{' '}
              {t('github.email_missing', { email: state.signing.data?.email ?? '' })}
            </Note>
          )}
        </>
      )}
      {key && (
        <Disclose summary={t('github.by_hand')}>
          <KeySteps>
            <CopyKey fingerprint={key.fingerprint} />
          </KeySteps>
          {!account && <p className={names.muted}>{t('github.by_hand_signed_out')}</p>}
        </Disclose>
      )}
      {github.error && <p className={names.muted}>{explain(github.error)}</p>}
    </Card>
  );
}

function CopyKey({ fingerprint }: { fingerprint: string }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { busy, copy } = usePublicKey(fingerprint);
  return (
    <Button icon={Copy} busy={busy} onClick={copy}>
      {t('signing.copy')}
    </Button>
  );
}
