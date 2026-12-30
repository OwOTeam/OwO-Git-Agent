import { FolderGit2 } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { projectLabels } from '../lib/addedConsent';
import { byPermission } from '../lib/permissions';
import { usePermissions, useSharing } from '../logic/permissions';
import type { Workspace } from '../logic/Root';
import { Gliding } from '../parts/Gliding';
import { useKit } from '../parts/kit';
import { CloudChoice, TaskChoice } from './AiChoices';
import { ProjectLogo } from './pictures';
import { AllSharing, ProjectSharing } from './TalkSharing';
import './permissions.css';

export type ProjectList = Pick<Workspace, 'projects' | 'loaded' | 'error' | 'reload'>;

/** The same projects that are in the sidebar. A second work tree shares its project's choices. */
export function Permissions({ list }: { list: ProjectList }) {
  const sharing = useSharing();
  return (
    <>
      <AllSharing sharing={sharing} />
      <Projects list={list} sharing={sharing} />
    </>
  );
}

type Sharing = ReturnType<typeof useSharing>;

function Projects({ list, sharing }: { list: ProjectList; sharing: Sharing }) {
  const { t, language } = useI18n();
  const { Card, Empty, Loading, Problem, names } = useKit();
  const [query, setQuery] = useState('');
  const search = useRef<HTMLInputElement>(null);
  const { reload } = list;
  // Another window may have answered a request while the project list here was idle.
  useEffect(() => {
    void reload();
  }, [reload]);
  // Keep the focus on the tab for arrow keys. A link, however, has just disappeared.
  useEffect(() => {
    const frame = requestAnimationFrame(() => {
      const current = document.activeElement;
      if (current === document.body || current?.matches('h2')) search.current?.focus();
    });
    return () => cancelAnimationFrame(frame);
  }, []);
  if (list.error) return <Problem error={list.error} onRetry={list.reload} />;
  if (!list.loaded) return <Loading />;
  if (!list.projects.length) return <Empty icon={FolderGit2} title={t('welcome.title')} />;
  const shown = byPermission(list.projects, query, language);
  const labels = projectLabels(shown);
  return (
    <Card title={t('permissions.projects')}>
      <input
        ref={search}
        data-focus
        type="search"
        className={names.input}
        aria-label={t('sidebar.search')}
        placeholder={t('sidebar.search')}
        value={query}
        onChange={(event) => setQuery(event.target.value)}
      />
      {!shown.length ? (
        <p role="status" className={names.none}>{t('sidebar.no_hits', { query })}</p>
      ) : (
        <>
          <div className={names.muted}>
            <p>{t('consent.cloud')}</p>
            <p>{t('permissions.files')}</p>
          </div>
          <Gliding className="permission-list" aria-label={t('settings.permissions')}>
            {shown.map((project, at) => (
              <Row key={project.id} project={project} label={labels[at]!.label} at={at} sharing={sharing} />
            ))}
          </Gliding>
        </>
      )}
    </Card>
  );
}

function Row({ project, at, label, sharing }: { project: Project; at: number; label: string; sharing: Sharing }) {
  const { t } = useI18n();
  const { Field, names } = useKit();
  const { draft, busy, save } = usePermissions(project);
  const row = useRef<HTMLLIElement>(null);
  // A change can move this row past dozens of others while the user is still on its first field.
  useLayoutEffect(() => {
    if (row.current?.contains(document.activeElement)) row.current.scrollIntoView({ block: 'nearest' });
  }, [at]);
  return (
    <li ref={row} data-key={project.id}>
      <span className="permission-list__name" title={project.path}>
        <ProjectLogo project={project} />
        <span>
          <strong>{project.name}</strong>
          {label !== project.name && <span className={names.muted}>{label}</span>}
        </span>
      </span>
      <Field label={t('permissions.cloud')}>
        <CloudChoice
          label={`${t('permissions.cloud')} · ${label}`}
          value={draft.ai_policy}
          onChange={(ai_policy) => void save({ ai_policy })}
          busy={busy}
        />
      </Field>
      <Field label={t('permissions.tasks')}>
        <TaskChoice
          label={`${t('permissions.tasks')} · ${label}`}
          value={draft.agent_policy}
          local={draft.ai_policy === 'local_only'}
          onChange={(agent_policy) => void save({ agent_policy })}
          busy={busy}
        />
      </Field>
      <ProjectSharing sharing={sharing} project={draft} label={label} />
    </li>
  );
}
