import {
  ArrowDown,
  ArrowUp,
  ChevronDown,
  ChevronRight,
  FolderPlus,
  Pin,
  Search,
  Settings2,
  SlidersHorizontal,
  TriangleAlert,
  X,
} from 'lucide-react';
import { useState } from 'react';
import type { Project, Summary } from '../api/types';
import { useI18n } from '../i18n';
import { filterProjects, groupProjects } from '../lib/filter';
import { shortcut } from '../lib/platform';
import { FileTree } from '../features/files/FileTree';
import { describeSummary, useClosedGroups, useTreeOpen } from '../logic/projects';
import { useShell } from '../logic/shell';
import { ProjectLogo } from '../features/pictures';
import { Icon, IconBtn } from './kit';

interface Props {
  projects: Project[];
  summaries: Map<string, Summary>;
  selected: string | null;
  inert: boolean;
  /** The project whose files are shown below the list. */
  project: Project | undefined;
  file: string | undefined;
  onOpenFile: (path: string) => void;
  onSelect: (id: string) => void;
  onAdd: () => void;
  onEdit: (project: Project) => void;
  onClose: () => void;
}

/** Projects in at most two levels: groups and what is in them. */
export function Side({ projects, summaries, selected, inert, project, file, onOpenFile, onSelect, onAdd, onEdit, onClose }: Props) {
  const { t, language } = useI18n();
  const { openSettings } = useShell();
  const [query, setQuery] = useState('');
  const folded = useClosedGroups();
  const tree = useTreeOpen();
  const hits = filterProjects(projects, query);
  const { pinned, groups } = groupProjects(hits, language);
  const row = (project: Project) => (
    <Row
      key={project.id}
      project={project}
      summary={summaries.get(project.id)}
      current={project.id === selected}
      onSelect={() => onSelect(project.id)}
      onEdit={() => onEdit(project)}
    />
  );
  return (
    <nav className="side glass thick" aria-label={t('sidebar.label')} inert={inert}>
      <div className="side-top">
        <strong>{t('sidebar.label')}</strong>
        <IconBtn icon={FolderPlus} label={t('sidebar.add')} onClick={onAdd} />
        <IconBtn icon={Settings2} label={t('settings.title')} onClick={() => openSettings('general')} />
        <IconBtn icon={X} label={t('sidebar.close')} className="narrow" onClick={onClose} />
      </div>
      <div className="find">
        <Icon of={Search} />
        <input
          type="search"
          value={query}
          placeholder={t('sidebar.search')}
          aria-label={t('sidebar.search')}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && hits[0]) onSelect(hits[0].id);
            if (event.key === 'Escape' && query) {
              event.stopPropagation();
              setQuery('');
            }
          }}
        />
        {query ? (
          <IconBtn icon={X} label={t('sidebar.clear')} onClick={() => setQuery('')} />
        ) : (
          <span className="kbd" title={t('sidebar.quick_hint')}>
            {shortcut('K')}
          </span>
        )}
      </div>
      <div className="grow scroll">
        {pinned.length > 0 && (
          <section>
            <h2 className="group">
              <Icon of={Pin} /> <span>{t('sidebar.pinned')}</span>
            </h2>
            <ul>{pinned.map(row)}</ul>
          </section>
        )}
        {groups.map((group) => {
          // While searching every hit is visible, even in a folded group.
          const open = query !== '' || !folded.isClosed(group.name);
          return (
            <section key={group.name}>
              <h2>
                <button type="button" className="group" aria-expanded={open} onClick={() => folded.toggle(group.name)}>
                  <Icon of={open ? ChevronDown : ChevronRight} />
                  <span>{group.name || t('sidebar.no_group')}</span>
                </button>
              </h2>
              {open && <ul>{group.projects.map(row)}</ul>}
            </section>
          );
        })}
        {projects.length > 0 && hits.length === 0 && <p className="hint">{t('sidebar.no_hits', { query })}</p>}
      </div>
      {project && (
        <section className="side-files" data-open={tree.open || undefined}>
          <h2>
            <button type="button" className="group" aria-expanded={tree.open} onClick={tree.toggle}>
              <Icon of={tree.open ? ChevronDown : ChevronRight} />
              <span>{t('tree.title', { project: project.name })}</span>
            </button>
          </h2>
          {tree.open && <FileTree key={project.id} project={project} opened={file} onOpen={onOpenFile} />}
        </section>
      )}
    </nav>
  );
}

interface RowProps {
  project: Project;
  summary: Summary | undefined;
  current: boolean;
  onSelect: () => void;
  onEdit: () => void;
}

function Row({ project, summary, current, onSelect, onEdit }: RowProps) {
  const { t } = useI18n();
  return (
    <li className="proj">
      <button
        type="button"
        className="side-b"
        aria-current={current || undefined}
        title={project.path}
        onClick={onSelect}
      >
        <ProjectLogo project={project} />
        <span className="who">
          <span>{project.name}</span>
          <small>{summary && describeSummary(summary, t)}</small>
        </span>
        {summary && !summary.error && <Marks summary={summary} />}
        {summary?.error && (
          <span className="marks">
            <span className="tag bad">
              <Icon of={TriangleAlert} />
            </span>
          </span>
        )}
      </button>
      <IconBtn
        icon={SlidersHorizontal}
        className="more"
        label={t('sidebar.edit', { project: project.name })}
        onClick={onEdit}
      />
    </li>
  );
}

/** A label only for conflicts: everything else is information, so plain numbers. */
function Marks({ summary }: { summary: Summary }) {
  const { t } = useI18n();
  return (
    <span className="marks">
      {summary.conflicts > 0 && (
        <span className="tag late" title={t('sidebar.conflicts', { count: summary.conflicts })}>
          <Icon of={TriangleAlert} />
          {summary.conflicts}
        </span>
      )}
      {summary.behind > 0 && (
        <span className="num" title={t('sidebar.behind', { count: summary.behind })}>
          <Icon of={ArrowDown} />
          {summary.behind}
        </span>
      )}
      {summary.ahead > 0 && (
        <span className="num" title={t('sidebar.ahead', { count: summary.ahead })}>
          <Icon of={ArrowUp} />
          {summary.ahead}
        </span>
      )}
      {summary.changed > 0 && (
        <span className="num" title={t('sidebar.changed', { count: summary.changed })}>
          {summary.changed}
        </span>
      )}
    </span>
  );
}
