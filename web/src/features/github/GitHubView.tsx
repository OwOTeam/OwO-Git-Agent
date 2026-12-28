import { GitFork, Plus } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import type { Project, Readme, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { useGit } from '../../logic/git';
import { useHosting, usePublish, useSignIn, type HubProps, type HubSection } from '../../logic/hosting';
import { useKit } from '../../parts/kit';
import { Account } from '../SigningSettings';
import { Remotes } from '../tools/Remotes';
import { Home } from './Home';
import { Issues } from './Issues';
import { Pulls } from './Pulls';
import { Releases } from './Releases';
import { RepositoryLink } from './RepositoryLink';
import { Rules } from './Rules';
import { Runs } from './Runs';

export interface SectionProps extends HubProps {
  /** The way to the repository and the choice between the sections. */
  head: ReactNode;
  readme: Readme | null;
}

const SECTIONS: Record<HubSection, (props: SectionProps) => ReactNode> = {
  home: Home,
  runs: Runs,
  pulls: Pulls,
  issues: Issues,
  releases: Releases,
  rules: Rules,
};

/** What a project has on GitHub besides its commits. */
export function GitHubView({ project, status, refresh }: { project: Project; status: Status; refresh: () => Promise<void> }) {
  const { t } = useI18n();
  const { Empty, Loading, Panes, Problem, Views, names } = useKit();
  const state = useHosting(project);
  const { repository, section } = state;
  if (!repository.data || state.waiting) {
    if (state.signedOut) return <SignIn onDone={repository.reload} />;
    if (state.missing) return <Publish project={project} hasRemotes={status.has_remotes} onDone={() => Promise.all([repository.reload(), refresh()]).then(() => {})} />;
    if (state.elsewhere) {
      return (
        <Panes
          left={<p className={names.muted}>{t('hub.elsewhere_text')}</p>}
          right={<Empty icon={GitFork} title={t('hub.elsewhere', { host: state.elsewhere })} />}
        />
      );
    }
    return (
      <Panes
        left={repository.error ? <Problem error={repository.error} onRetry={repository.reload} /> : <Loading />}
        right={null}
      />
    );
  }
  const { data } = repository;
  const Shown = SECTIONS[section];
  const head = (
    <div className="hub-head">
      <RepositoryLink repository={data} />
      <Views
        label={t('hub.sections')}
        value={section}
        options={state.sections.map((id) => ({ id, label: t(`hub.${id}`) }))}
        onChange={(id) => state.setSection(id as HubSection)}
      />
    </div>
  );
  return <Shown key={section} {...{ project, status, refresh, head }} repository={data} readme={state.readme} />;
}

function SignIn({ onDone, head }: { head?: ReactNode; onDone: () => Promise<void> }) {
  const { t } = useI18n();
  const { Empty, Panes } = useKit();
  const signing = useSignIn(onDone);
  return (
    <Panes
      head={head}
      left={<Account state={signing} />}
      right={
        <Empty icon={GitFork} title={t('hub.signed_out')}>
          <p>{t('hub.signed_out_text')}</p>
        </Empty>
      }
    />
  );
}

/** For a project that is only on this computer. */
function Publish({ project, hasRemotes, onDone }: { project: Project; hasRemotes: boolean; onDone: () => Promise<void> }) {
  const { t } = useI18n();
  const { Button, Empty, Field, Loading, Panes, Problem, Views, names } = useKit();
  const state = usePublish(project, onDone);
  const git = useGit(project);
  const { owners, draft, change } = state;
  const signedOut = ['github_signed_out', 'github_token_rejected'].includes(owners.error?.code ?? '');
  const [mode, setMode] = useState('create');
  const head = (
    <div className="hub-head">
      <Views
        label={t('hub.missing')}
        value={mode}
        options={[
          { id: 'connect', label: t('hub.link_existing') },
          { id: 'create', label: t('hub.new_repository') },
        ]}
        onChange={(next) => {
          setMode(next);
          if (next === 'connect' && !hasRemotes) void git.addRemote([]);
        }}
      />
    </div>
  );
  if (mode === 'connect') return <Panes head={head} left={<Remotes project={project} />} right={null} />;
  if (signedOut) return <SignIn head={head} onDone={owners.reload} />;
  return (
    <Panes
      head={head}
      left={
        <>
          <h2>{t('hub.create_title')}</h2>
          {owners.error && !owners.data && <Problem error={owners.error} onRetry={owners.reload} />}
          {owners.loading && <Loading />}
          {owners.data && (
            <form
              className={names.stack}
              onSubmit={(event) => {
                event.preventDefault();
                void state.create(true);
              }}
            >
              <Field label={t('hub.owner')}>
                <select className={names.input} value={draft.owner} onChange={(event) => change({ owner: event.target.value })}>
                  {owners.data.map((owner) => (
                    <option key={owner.login} value={owner.login}>
                      {owner.organization ? t('hub.organization', { name: owner.login }) : owner.login}
                    </option>
                  ))}
                </select>
              </Field>
              <Field label={t('hub.name')} hint={state.renamed ? t('hub.renamed', { name: state.result }) : undefined}>
                <input className={names.input} value={draft.name} spellCheck={false} onChange={(event) => change({ name: event.target.value })} />
              </Field>
              <Field label={t('hub.description')}>
                <input className={names.input} value={draft.description} onChange={(event) => change({ description: event.target.value })} />
              </Field>
              <div className={names.stack}>
                <Views
                  label={t('hub.visibility')}
                  value={draft.private ? 'private' : 'public'}
                  options={[
                    { id: 'private', label: t('hub.private') },
                    { id: 'public', label: t('hub.public') },
                  ]}
                  onChange={(id) => change({ private: id === 'private' })}
                />
                <p className={names.muted}>{t(draft.private ? 'hub.private_hint' : 'hub.public_hint')}</p>
                <Views
                  label={t('hub.connection')}
                  value={draft.ssh ? 'ssh' : 'https'}
                  options={[
                    { id: 'https', label: 'HTTPS' },
                    { id: 'ssh', label: 'SSH' },
                  ]}
                  onChange={(id) => change({ ssh: id === 'ssh' })}
                />
                <p className={names.muted}>{t(draft.ssh ? 'hub.ssh_hint' : 'hub.https_hint')}</p>
              </div>
              <div className={names.row}>
                <Button type="submit" kind="primary" busy={state.busy === 'push'} disabled={!state.result || state.busy !== null}>
                  {t('hub.create')}
                </Button>
                <Button icon={Plus} busy={state.busy === 'create'} disabled={!state.result || state.busy !== null} onClick={() => void state.create(false)}>
                  {t('hub.create_only')}
                </Button>
              </div>
            </form>
          )}
        </>
      }
      right={
        <Empty icon={GitFork} title={t('hub.missing')}>
          <p>{t('hub.publish_hint', { name: state.result || project.name })}</p>
        </Empty>
      }
    />
  );
}
