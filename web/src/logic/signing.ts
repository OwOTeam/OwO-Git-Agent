import { useEffect, useRef, useState } from 'react';
import { api } from '../api/client';
import type { GitHubState, Project, Signing, SigningKey } from '../api/types';
import { useI18n } from '../i18n';
import { announceHosting } from '../lib/changed';
import { useResource } from '../lib/useResource';
import { useCopy } from './copy';
import { useAction, useShell } from './shell';

/** What applies to a project, for the hints next to "commit" and "tag". */
export function useProjectSigning(project: Project) {
  const { t } = useI18n();
  const { section } = useShell();
  const { busy, run } = useAction();
  // Closing the settings may have changed it.
  const key = `${project.id}:${section === null}`;
  const signing = useResource(key, () => api.get<Signing>('/signing', { project: project.id }));
  const { data } = signing;
  return {
    ...signing,
    busy: busy !== null,
    /** For a project whose own settings win over the general ones. */
    turnOnHere: () =>
      run({ name: 'here', project, operation: t('signing.turn_on_here') }, async () => {
        const change = { scope: 'project', key: data!.key, sign_commits: true, sign_tags: true };
        await api.put(`/signing?project=${project.id}`, change);
        await signing.reload();
      }),
  };
}

const isOnGitHub = (key: SigningKey, github: GitHubState | undefined) =>
  github?.keys.find((known) => known.key_id && key.fingerprint.toUpperCase().endsWith(known.key_id.toUpperCase()));

export function useGitHubAccount(refresh = 0) {
  return useResource('github', () => api.get<GitHubState>('/github'), refresh);
}

export function useGitHubSettingsTarget(ready: boolean) {
  const { settingsTarget } = useShell();
  const target = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!ready || settingsTarget !== 'github') return;
    target.current?.focus({ preventScroll: true });
    target.current?.scrollIntoView({ block: 'start' });
  }, [ready, settingsTarget]);
  return target;
}

/** Key, defaults and the GitHub account, for all projects. */
export function useSigning() {
  const { t } = useI18n();
  const { notify, confirm } = useShell();
  const { busy, run } = useAction();
  const signing = useResource('signing', () => api.get<Signing>('/signing'));
  const [waiting, setWaiting] = useState(false);
  const [signedOut, setSignedOut] = useState(false);
  // While the user is on the page of GitHub, look whether they are done.
  const github = useGitHubAccount(waiting ? 2000 : 0);
  const login = github.data?.login ?? null;
  // Undefined until it is known, so that opening this does not count as a change.
  const account = github.data && (github.data.account?.login ?? null);
  const before = useRef(account);
  useEffect(() => {
    if (before.current !== undefined && account !== undefined && account !== before.current) announceHosting();
    if (account !== undefined) before.current = account;
  }, [account]);
  useEffect(() => {
    setWaiting(login !== null);
  }, [login]);

  const state = signing.data;
  const key = state?.keys.find((item) => item.fingerprint === state.key);
  const known = key && isOnGitHub(key, github.data);
  const [draft, setDraft] = useState<{ name?: string; email?: string; passphrase: boolean }>({ passphrase: true });
  const name = draft.name ?? state?.name ?? '';
  const email = draft.email ?? state?.email ?? '';

  const save = (change: Partial<{ key: string; sign_commits: boolean; sign_tags: boolean }>) =>
    run('save', async () => {
      if (!state) return;
      const next = { key: state.key, sign_commits: state.sign_commits, sign_tags: state.sign_tags, ...change };
      await api.put<Signing>('/signing', { scope: 'all', ...next });
      await signing.reload();
    });
  return {
    signing,
    github,
    key,
    busy,
    /** The key is in the account, so signatures count there. */
    onGitHub: Boolean(known),
    keyOnGitHub: (item: SigningKey) => Boolean(isOnGitHub(item, github.data)),
    /** GitHub compares the address of the commit with the key and the account. */
    emailMatches: !known || known.verified_emails.some((item) => item.toLowerCase() === state?.email.toLowerCase()),
    choose: (fingerprint: string) => save({ key: fingerprint }),
    signCommits: (on: boolean) => save({ sign_commits: on }),
    signTags: (on: boolean) => save({ sign_tags: on }),
    name,
    email,
    passphrase: draft.passphrase,
    change: (part: Partial<typeof draft>) => setDraft({ ...draft, ...part }),
    canCreate: name.trim() !== '' && email.includes('@'),
    create: () =>
      run('create', async () => {
        const { fingerprint } = await api.post<{ fingerprint: string }>('/signing/keys', {
          name,
          email,
          passphrase: draft.passphrase,
        });
        // The first key is used at once. A second one is only offered.
        if (!state?.key) {
          await api.put('/signing', { scope: 'all', key: fingerprint, sign_commits: true, sign_tags: true });
        }
        await signing.reload();
        notify({ tone: 'ok', title: t('signing.created') });
      }),
    /** For `gh`, after it was installed. Without a word, nothing would seem to have happened. */
    lookAgain: () =>
      run('look', async () => {
        const { gh_installed } = await api.get<GitHubState>('/github');
        await github.reload();
        notify(gh_installed ? { tone: 'ok', title: t('github.gh_found') } : { tone: 'attention', title: t('github.gh_still_missing') });
      }),
    signIn: () => run('login', () => api.post('/github/login').then(github.reload)),
    cancelSignIn: () => run('cancel', () => api.remove('/github/login').then(github.reload)),
    /** Of `gh`, which others on this computer use as well. */
    signOut: () =>
      run('sign-out', async () => {
        const agreed = await confirm({
          title: t('github.log_out_title', { account: github.data?.account?.login ?? 'GitHub' }),
          lines: [t('github.log_out_text'), t('github.log_out_keeps')],
          confirm: t('github.log_out'),
        });
        if (!agreed) return;
        await api.remove('/github');
        setSignedOut(true);
        await github.reload();
      }),
    /** Just now. GitHub still knows the permission. */
    signedOut: signedOut && !github.data?.source,
    saveToken: (token: string) => run('token', () => api.put('/github/token', { token }).then(github.reload)),
    forgetToken: () =>
      run('forget', async () => {
        const agreed = await confirm({
          title: t('github.forget_title'),
          lines: [t('github.forget_text'), t('github.log_out_keeps')],
          confirm: t('github.sign_out'),
          danger: true,
        });
        if (agreed) await api.remove('/github/token').then(github.reload);
      }),
    sendKey: () =>
      run('send', async () => {
        const account = github.data?.account?.login ?? '';
        const agreed = await confirm({
          title: t('github.send_title', { account }),
          lines: [t('github.send_text')],
          items: [key!.fingerprint],
          confirm: t('github.send'),
        });
        if (!agreed) return;
        await api.post('/github/keys', { fingerprint: key!.fingerprint });
        await github.reload();
        notify({ tone: 'ok', title: t('github.sent') });
      }),
  };
}

export type SigningSettings = ReturnType<typeof useSigning>;

/** Copies the public part of a key. GPG can take a moment, so it is asked before anybody clicks. */
export function usePublicKey(fingerprint: string) {
  const { t } = useI18n();
  const { busy, run } = useAction();
  const copy = useCopy();
  const get = () => api.get<{ public_key: string }>(`/signing/keys/${fingerprint}/public`);
  const ahead = useResource(fingerprint, get);
  return {
    busy: busy !== null,
    copy: () => run('copy', async () => copy((ahead.data ?? (await get())).public_key, t('signing.copied'))),
  };
}
