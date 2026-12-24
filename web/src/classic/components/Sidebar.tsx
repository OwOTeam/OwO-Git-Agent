import {
  ArrowDown,
  ArrowUp,
  ChevronDown,
  ChevronRight,
  FolderPlus,
  PanelLeftClose,
  PanelLeftOpen,
  Pin,
  Search,
  Settings2,
  SlidersHorizontal,
  TriangleAlert,
  X,
} from 'lucide-react';
import { useState } from 'react';
import type { Project, Summary } from '../../api/types';
import { useI18n } from '../../i18n';
import { filterProjects, groupProjects } from '../../lib/filter';
import { shortcut } from '../../lib/platform';
import { FileTree } from '../../features/files/FileTree';
import { describeSummary, useClosedGroups, useTreeOpen } from '../../logic/projects';
import { useShell } from '../../logic/shell';
import { ProjectLogo } from '../../features/pictures';
import { Badge, IconButton } from './ui';

interface Props {
  projects: Project[];
  summaries: Map<string, Summary>;
  selected: string | null;
  /** Only a narrow rail with initials. */
  folded: boolean;
  onFold: (folded: boolean) => void;
  /** The project whose files are shown below the list. */
  project: Project | undefined;
  file: string | undefined;
  onOpenFile: (path: string) => void;
  onSelect: (id: string) => void;
  onAdd: () => void;
  onEdit: (project: Project) => void;
}

export function Sidebar({ projects, summaries, selected, folded, onFold, project, file, onOpenFile, onSelect, onAdd, onEdit }: Props) {
  const { t, language } = useI18n();
  const { openSettings } = useShell();
  const [query, setQuery] = useState('');
  const groupsClosed = useClosedGroups();
  const tree = useTreeOpen();
  const hits = folded ? projects : filterProjects(projects, query);
  const { pinned, groups } = groupProjects(hits, language);

  const row = (project: Project) => (
    <Row
      key={project.id}
      project={project}
      summary={summaries.get(project.id)}
      current={project.id === selected}
      folded={folded}
      onSelect={() => onSelect(project.id)}
      onEdit={() => onEdit(project)}
    />
  );
  const settings = (
    <IconButton icon={Settings2} label={t('settings.title')} onClick={() => openSettings('general')} />
  );

  return (
    <nav className="sidebar" aria-label={t('sidebar.label')}>
      <header className="sidebar__header">
        {!folded && (
          <>
            <img src="/icon.svg" alt="" width={32} height={32} />
            <strong>OwO Git Agent</strong>
            <IconButton icon={FolderPlus} label={t('sidebar.add')} onClick={onAdd} />
            {settings}
          </>
        )}
        <IconButton
          icon={folded ? PanelLeftOpen : PanelLeftClose}
          className="only-wide"
          label={t(folded ? 'sidebar.unfold' : 'sidebar.fold')}
          aria-expanded={!folded}
          onClick={() => onFold(!folded)}
        />
        {folded && (
          <>
            <IconButton icon={FolderPlus} label={t('sidebar.add')} onClick={onAdd} />
            {settings}
          </>
        )}
      </header>
      {!folded && (
        <div className="search">
          <Search size={16} aria-hidden />
          <input
            type="search"
            value={query}
            placeholder={t('sidebar.search')}
            aria-label={t('sidebar.search')}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter' && hits[0]) onSelect(hits[0].id);
              if (event.key === 'Escape') setQuery('');
            }}
          />
          {query ? (
            <IconButton icon={X} label={t('sidebar.clear')} onClick={() => setQuery('')} />
          ) : (
            <kbd title={t('sidebar.quick_hint')}>{shortcut('K')}</kbd>
          )}
        </div>
      )}
      <div className="sidebar__list">
        {pinned.length > 0 && (
          <section>
            <h2 className="group group--static">
              <Pin size={14} aria-hidden /> <span className={folded ? 'visually-hidden' : ''}>{t('sidebar.pinned')}</span>
            </h2>
            <ul>{pinned.map(row)}</ul>
          </section>
        )}
        {groups.map((group) => {
          // While searching every hit is visible, even in a closed group.
          const open = folded || query !== '' || !groupsClosed.isClosed(group.name);
          return (
            <section key={group.name}>
              {!folded && (
                <h2>
                  <button
                    type="button"
                    className="group"
                    aria-expanded={open}
                    onClick={() => groupsClosed.toggle(group.name)}
                  >
                    {open ? <ChevronDown size={14} aria-hidden /> : <ChevronRight size={14} aria-hidden />}
                    <span>{group.name || t('sidebar.no_group')}</span>
                    <span className="group__count">{group.projects.length}</span>
                  </button>
                </h2>
              )}
              {open && <ul>{group.projects.map(row)}</ul>}
            </section>
          );
        })}
        {projects.length > 0 && hits.length === 0 && <p className="hint">{t('sidebar.no_hits', { query })}</p>}
      </div>
      {project && !folded && (
        <section className="sidebar__files" data-open={tree.open || undefined}>
          <h2>
            <button type="button" className="group" aria-expanded={tree.open} onClick={tree.toggle}>
              {tree.open ? <ChevronDown size={14} aria-hidden /> : <ChevronRight size={14} aria-hidden />}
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
  folded: boolean;
  onSelect: () => void;
  onEdit: () => void;
}

function Row({ project, summary, current, folded, onSelect, onEdit }: RowProps) {
  const { t } = useI18n();
  const state = summary && describeSummary(summary, t);
  const main = {
    type: 'button' as const,
    'aria-current': current || undefined,
    onClick: onSelect,
  };
  if (folded) {
    const attention = Boolean(summary && (summary.error || summary.conflicts));
    return (
      <li className={`row ${current ? 'row--current' : ''}`}>
        <button {...main} className="row__initials" title={`${project.name}\n${state ?? ''}`} aria-label={project.name}>
          <ProjectLogo project={project} />
          {attention && <TriangleAlert size={12} aria-hidden />}
        </button>
      </li>
    );
  }
  return (
    <li className={`row ${current ? 'row--current' : ''}`}>
      <button {...main} className="row__main" title={project.path}>
        <ProjectLogo project={project} />
        <span className="row__name">{project.name}</span>
        <span className="row__branch">{state}</span>
        {summary && !summary.error && (
          <span className="row__badges">
            {summary.conflicts > 0 && (
              <Badge tone="danger" title={t('sidebar.conflicts', { count: summary.conflicts })}>
                <TriangleAlert size={12} aria-hidden /> {summary.conflicts}
              </Badge>
            )}
            {summary.behind > 0 && (
              <Badge tone="primary" title={t('sidebar.behind', { count: summary.behind })}>
                <ArrowDown size={12} aria-hidden />
                {summary.behind}
              </Badge>
            )}
            {summary.ahead > 0 && (
              <Badge tone="primary" title={t('sidebar.ahead', { count: summary.ahead })}>
                <ArrowUp size={12} aria-hidden />
                {summary.ahead}
              </Badge>
            )}
            {summary.changed > 0 && (
              <Badge title={t('sidebar.changed', { count: summary.changed })}>{summary.changed}</Badge>
            )}
          </span>
        )}
      </button>
      <IconButton
        icon={SlidersHorizontal}
        className="row__edit"
        label={t('sidebar.edit', { project: project.name })}
        onClick={onEdit}
      />
    </li>
  );
}
