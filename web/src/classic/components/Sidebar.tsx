import {
  ChevronDown,
  ChevronRight,
  Menu,
  PanelLeftClose,
  PanelLeftOpen,
  Pin,
  Plus,
  Search,
  Settings2,
  SlidersHorizontal,
  TriangleAlert,
  X,
} from 'lucide-react';
import { Fragment, useState, type MouseEvent } from 'react';
import type { Project, Standing, Summary } from '../../api/types';
import { useI18n } from '../../i18n';
import { filterProjects, groupProjects } from '../../lib/filter';
import { shortcut } from '../../lib/platform';
import { FileTree } from '../../features/files/FileTree';
import { CornerLamp, GroupLamp, Lamp, LampLine } from '../../features/lamps/Lamp';
import { QueueMark } from '../../features/queue/QueueMark';
import { TreeRows } from '../../features/trees/TreeRows';
import { VisitNotice } from '../../features/visits/VisitNotice';
import { useLampSign } from '../../logic/lamps';
import { useToDesks } from '../../logic/openDesks';
import { describeRow, useClosedGroups, useTreeOpen } from '../../logic/projects';
import { useShell } from '../../logic/shell';
import { useSidebarMenus } from '../../logic/sidebarMenus';
import { useFamily } from '../../logic/trees';
import { useUpdate } from '../../logic/update';
import { useVisitNotice } from '../../logic/visits';
import { EDITION, NAME } from '../../lib/version';
import { Gliding } from '../../parts/Gliding';
import { ProjectStates } from '../../parts/ProjectStates';
import { inset } from '../../parts/inset';
import { StandingMark } from '../../parts/Standing';
import { Unfold } from '../../parts/Unfold';
import { ProjectLogo } from '../../features/pictures';
import { IconButton } from './ui';

interface Props {
  projects: Project[];
  summaries: Map<string, Summary>;
  standings: Map<string, Standing>;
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
  onChanged: () => Promise<void>;
}

export function Sidebar({
  projects,
  summaries,
  standings,
  selected,
  folded,
  onFold,
  project,
  file,
  onOpenFile,
  onSelect,
  onAdd,
  onEdit,
  onChanged,
}: Props) {
  const { t, language } = useI18n();
  const { openSettings } = useShell();
  const { fresh } = useUpdate();
  const [query, setQuery] = useState('');
  const groupsClosed = useClosedGroups();
  const tree = useTreeOpen();
  const hits = folded ? projects : filterProjects(projects, query);
  const { home, around } = useFamily();
  const { pinned, groups, depth } = groupProjects(hits, language, (project) => around(project)?.id);
  const menus = useSidebarMenus({ folded: groupsClosed, groups, onSelect, onEdit, onChanged, summaries });
  const homeId = project && home(project).id;
  const toDesks = useToDesks(onSelect);

  const row = (project: Project) => (
    <Fragment key={project.id}>
      <Row
        project={project}
        summary={summaries.get(project.id)}
        around={around(project)}
        depth={depth.get(project.id) ?? 0}
        standing={standings.get(project.id)}
        // The narrow rail has no room for further folders.
        current={project.id === (folded ? homeId : selected)}
        inUse={project.id === homeId}
        folded={folded}
        onSelect={() => onSelect(project.id)}
        onDesks={toDesks}
        onEdit={() => onEdit(project)}
        onMenu={(event) => menus.project(event, project)}
      />
      {!folded && <TreeRows project={project} onSelect={onSelect} onMenu={menus.tree} />}
    </Fragment>
  );
  const settings = (
    <IconButton
      icon={Settings2}
      label={fresh ? t('update.settings', { version: fresh }) : t('settings.title')}
      data-tour="settings"
      data-news={fresh ?? undefined}
      onClick={() => openSettings('general')}
    />
  );

  return (
    <nav className="sidebar" aria-label={t('sidebar.label')} tabIndex={-1}>
      <header className="sidebar__header">
        {!folded && (
          <>
            <img src="/icon.svg" alt="" width={32} height={32} />
            <strong>
              {NAME} <small>({EDITION})</small>
            </strong>
            <IconButton icon={Plus} label={t('sidebar.add')} onClick={onAdd} />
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
            <IconButton icon={Plus} label={t('sidebar.add')} onClick={onAdd} />
            {settings}
          </>
        )}
      </header>
      {!folded && (
        <div className="search" data-tour="find">
          <Search size={16} aria-hidden />
          <input
            type="search"
            value={query}
            placeholder={t('sidebar.search')}
            aria-label={t('sidebar.search')}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter' && hits[0]) onSelect(hits[0].id);
              // First the search, then the list on a narrow screen.
              if (event.key === 'Escape' && query) {
                event.stopPropagation();
                setQuery('');
              }
            }}
          />
          {query ? (
            <IconButton icon={X} label={t('sidebar.clear')} onClick={() => setQuery('')} />
          ) : (
            <kbd title={t('sidebar.quick_hint')}>{shortcut('K')}</kbd>
          )}
        </div>
      )}
      <div className="sidebar__list" data-tour="projects" data-quiet-bars>
        {pinned.length > 0 && (
          <section>
            <h2 className="group group--static">
              <Pin size={14} aria-hidden /> <span className={folded ? 'visually-hidden' : ''}>{t('sidebar.pinned')}</span>
            </h2>
            <Gliding flock="projects">{pinned.map(row)}</Gliding>
          </section>
        )}
        {groups.map((group) => {
          // While searching every hit is visible, even in a closed group.
          const open = folded || query !== '' || !groupsClosed.isClosed(group.name);
          return (
            <section key={group.name}>
              {!folded && (
                <h2 onContextMenu={(event) => menus.group(event, group)}>
                  <button
                    type="button"
                    className="group"
                    aria-expanded={open}
                    onClick={() => groupsClosed.toggle(group.name)}
                  >
                    {open ? <ChevronDown size={14} aria-hidden /> : <ChevronRight size={14} aria-hidden />}
                    <span>{group.name || t('sidebar.no_group')}</span>
                    {!open && <GroupLamp projects={group.projects} />}
                    <span className="group__count">{group.projects.length}</span>
                  </button>
                </h2>
              )}
              <Unfold>{open && <Gliding flock="projects">{group.projects.map(row)}</Gliding>}</Unfold>
            </section>
          );
        })}
        {projects.length > 0 && hits.length === 0 && <p className="hint">{t('sidebar.no_hits', { query })}</p>}
      </div>
      <QueueMark small={folded} />
      {project && !folded && (
        <section className="sidebar__files" data-tour="files" data-open={tree.open || undefined}>
          <h2>
            <button type="button" className="group" aria-expanded={tree.open} onClick={tree.toggle}>
              {tree.open ? <ChevronDown size={14} aria-hidden /> : <ChevronRight size={14} aria-hidden />}
              <span>{t('tree.title', { project: project.name })}</span>
            </button>
          </h2>
          <Unfold fills>{tree.open && <FileTree key={project.id} project={project} opened={file} onOpen={onOpenFile} onSelect={onSelect} />}</Unfold>
        </section>
      )}
      <VisitNotice small={folded} />
    </nav>
  );
}

/** Opens the list where there is no room for it. The lamps and the notice at its foot are out of sight then. */
export function SidebarButton({ onOpen }: { onOpen: () => void }) {
  const { t } = useI18n();
  const visit = useVisitNotice()?.words;
  const sign = useLampSign();
  const words = [t('sidebar.open'), visit, ...(sign?.lines ?? [])].filter(Boolean);
  return (
    <IconButton
      icon={Menu}
      className="only-narrow"
      label={words.join(' · ')}
      title={words.join('\n')}
      data-news={visit}
      mark={sign && <CornerLamp light={sign.light} />}
      onClick={onOpen}
    />
  );
}

interface RowProps {
  project: Project;
  summary: Summary | undefined;
  /** The project it is a submodule of, and how far below that it is shown. */
  around: Project | undefined;
  depth: number;
  standing: Standing | undefined;
  current: boolean;
  /** It, or one of its further folders, is open. */
  inUse: boolean;
  folded: boolean;
  onSelect: () => void;
  onDesks: (project: Project) => void;
  onEdit: () => void;
  onMenu: (event: MouseEvent) => void;
}

function Row({
  project,
  summary,
  around,
  depth,
  standing,
  current,
  inUse,
  folded,
  onSelect,
  onDesks,
  onEdit,
  onMenu,
}: RowProps) {
  const { t } = useI18n();
  const state = describeRow(summary, around, t);
  const group = !around && project.pinned && (project.group || t('sidebar.no_group'));
  const main = {
    type: 'button' as const,
    'aria-current': current || undefined,
    onClick: onSelect,
  };
  if (folded) {
    const attention = Boolean(summary && (summary.error || summary.conflicts || summary.leaks.urgent));
    return (
      <li
        className={`row ${current ? 'row--current' : ''}`}
        data-key={`project ${project.id}`}
        data-tour={inUse ? 'project' : undefined}
        onContextMenu={onMenu}
      >
        <button {...main} className="row__initials" title={[project.name, state, group].filter(Boolean).join('\n')} aria-label={project.name}>
          <ProjectLogo project={project} />
          {attention && <TriangleAlert size={12} aria-hidden />}
        </button>
        <Lamp project={project} isRail onOpen={onDesks} />
      </li>
    );
  }
  return (
    <li
      className={`row ${current ? 'row--current' : ''}`}
      data-key={`project ${project.id}`}
      style={inset(depth)}
      data-tour={inUse ? 'project' : undefined}
      onContextMenu={onMenu}
    >
      <button {...main} className="row__main" title={project.path}>
        <ProjectLogo project={project} />
        <span className="row__title">
          <span className="row__name">{project.name}</span>
          {standing && <StandingMark standing={standing} />}
        </span>
        <LampLine project={project}>
          <span className="row__branch">{state}</span>
        </LampLine>
        {group && <small className="row__branch">{t('project.group')} · {group}</small>}
        {summary && <ProjectStates summary={summary} />}
      </button>
      <Lamp project={project} onOpen={onDesks} />
      <IconButton
        icon={SlidersHorizontal}
        className="row__edit"
        label={t('sidebar.edit', { project: project.name })}
        onClick={onEdit}
      />
    </li>
  );
}
