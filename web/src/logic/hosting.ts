import { useEffect, useState } from 'react';
import { api } from '../api/client';
import type { Owner, Project, Published, Readme, Repository, Status } from '../api/types';
import { useI18n } from '../i18n';
import { announce, announceHosting, useChanged } from '../lib/changed';
import { mimeOf } from '../lib/formats';
import { sameContent, useResource } from '../lib/useResource';
import { useSecretCheck } from './secrets';
import { useAction, useShell } from './shell';
import { useSigning } from './signing';
import { useTransfers } from './transfers';
import { useTransferWords } from './transferWords';

export const HUB_SECTIONS = ['home', 'runs', 'pulls', 'issues', 'releases', 'rules'] as const;
export type HubSection = (typeof HUB_SECTIONS)[number];

const SECTION_KEY = 'owo-hub';

/** What the parts of the GitHub view have in common. */
export interface HubProps {
  project: Project;
  repository: Repository;
  status: Status;
  refresh: () => Promise<void>;
}

interface Asked {
  project: string;
  section: HubSection;
  /** What to show there, for example a branch. */
  of: string;
}

/** Where to begin the next time the view opens. */
let asked: Asked | null = null;
export const askForSection = (wish: Asked) => {
  asked = wish;
};
export const sectionAskedFor = (project: Project) => (asked?.project === project.id ? asked : null);
export const forgetSection = () => {
  asked = null;
};

/** The repository on GitHub, or what is missing to have one. */
export function useHosting(project: Project) {
  const repository = useResource(project.id, () => api.get<Repository>(`/projects/${project.id}/github`), 300_000);
  const readme = useResource(
    repository.data ? JSON.stringify([project.id, repository.data.url, repository.data.default_branch]) : null,
    // In an object: "there is none" is an answer, too, and not the same as none yet.
    async () => ({ found: await readHostedReadme(project) }),
    300_000,
    sameContent,
  );
  const first = readme.data?.found ?? null;
  const [chosen, choose] = useState<HubSection | null>(() => sectionAskedFor(project)?.section ?? null);
  // Without a README there is no first page.
  const sections = HUB_SECTIONS.filter((name) => name !== 'home' || first);
  const last = sections.find((name) => name === localStorage.getItem(SECTION_KEY)) ?? 'runs';
  const wanted = chosen ?? (first ? 'home' : last);
  const { error } = repository;
  useChanged(project.id, () => {
    if (error?.code === 'not_on_github') return repository.reload();
  });
  return {
    repository,
    missing: !repository.data && error?.code === 'not_on_github' && !error.detail,
    /** The remote is with another provider. */
    elsewhere: !repository.data && error?.code === 'not_on_github' ? error.detail : '',
    signedOut: !repository.data && ['github_signed_out', 'github_token_rejected'].includes(error?.code ?? ''),
    readme: first,
    /** Whether there is a first page is not known yet. */
    waiting: readme.loading,
    sections,
    section: sections.includes(wanted) ? wanted : last,
    setSection: (next: HubSection) => {
      if (next !== 'home') localStorage.setItem(SECTION_KEY, next);
      choose(next);
    },
  };
}

export function readHostedReadme(project: Project, path?: string, signal?: AbortSignal): Promise<Readme | null> {
  return api.get(`/projects/${project.id}/github/readme`, { path }, undefined, signal);
}

/** A picture of the README. Null if there is none at this place. */
export async function readHosted(project: Project, path: string): Promise<Blob | null> {
  try {
    return new Blob([await api.bytes(`/projects/${project.id}/github/file`, { path })], { type: mimeOf(path) });
  } catch {
    return null;
  }
}

/** Signing in right where it is needed. */
export function useSignIn(onDone: () => Promise<void>) {
  const signing = useSigning();
  const account = signing.github.data?.account?.login;
  const [before] = useState(account);
  useEffect(() => {
    if (account && account !== before) void onDone();
  }, [account]);
  return signing;
}

const plainName = (name: string) => name.trim().replaceAll(/[^\w.-]+/g, '-').replace(/^[-.]+|-+$/g, '');

/** Creates a repository for a project that has none. */
export function usePublish(project: Project, onDone: () => Promise<void>) {
  const { t, explain } = useI18n();
  const { confirm, notify } = useShell();
  const check = useSecretCheck();
  const { watch } = useTransfers();
  const words = useTransferWords();
  const { busy, run } = useAction();
  const owners = useResource(project.id, () => api.get<Owner[]>('/github/owners'));
  const [draft, setDraft] = useState({
    owner: '',
    name: plainName(project.name),
    description: '',
    // The careful choice: it can be opened later, but not taken back.
    private: true,
    ssh: false,
  });
  const owner = draft.owner || owners.data?.[0]?.login || '';
  const name = plainName(draft.name);
  return {
    owners,
    draft: { ...draft, owner },
    change: (part: Partial<typeof draft>) => setDraft({ ...draft, ...part }),
    /** GitHub allows only some characters, so this is what it will be called. */
    result: owner && name ? `${owner}/${name}` : '',
    renamed: name !== draft.name.trim(),
    busy,
    /** Without `push` the repository is connected, but stays empty for now. */
    create: async (push: boolean) => {
      const secret = draft.private;
      const agreed = await confirm({
        title: t(secret ? 'hub.private_title' : 'hub.public_title', { name: `${owner}/${name}` }),
        lines: [t(secret ? 'hub.private_text' : 'hub.public_text'), t(push ? 'hub.pushes_text' : 'hub.pushes_nothing')],
        confirm: t(!secret ? 'hub.create_public' : push ? 'hub.create' : 'hub.create_only'),
      });
      if (!agreed) return;
      await run({ name: push ? 'push' : 'create', project, operation: t(push ? 'hub.create' : 'hub.create_only') }, async () => {
        const accepted = push ? await check(project, { before: 'push' }) : [];
        if (!accepted) return;
        const body = { ...draft, owner, name, push, accepted };
        const create = () => api.post<Published>(`/projects/${project.id}/github`, body);
        const { result: done, last, error } = push
          ? await watch(project.id, 'publish', create)
          : { result: await create(), last: undefined, error: undefined };
        if (!done) throw error;
        await onDone();
        announce(project.id);
        announceHosting();
        const trouble = done.error && last ? words.trouble(last, project.name, {}) : null;
        const outcome = done.error ? 'created_not_pushed' : done.pushed ? 'created' : 'created_only';
        notify({
          ...trouble,
          tone: trouble?.tone ?? (done.error ? 'attention' : 'ok'),
          title: t(done.error === 'push_unconfirmed' ? 'transfer.publish_unknown' : `hub.${outcome}`, { name: `${owner}/${name}` }),
          text: trouble?.text ?? (last?.end?.outcome === 'arrived' ? words.success(last, project.name)?.text : undefined),
          detail: done.error && !trouble ? [explain({ code: done.error, detail: done.detail } as never), done.detail].join('\n') : trouble?.detail,
        });
      });
    },
  };
}
