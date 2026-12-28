import {
  ChevronDown,
  ChevronRight,
  Pin,
  Plus,
  Search,
  Settings2,
  SlidersHorizontal,
  TriangleAlert,
  X,
} from 'lucide-react';
import { Fragment, useState, type MouseEvent } from 'react';
import type { Project, Standing, Summary } from '../api/types';
import { useI18n } from '../i18n';
import { filterProjects, groupProjects } from '../lib/filter';
import { shortcut } from '../lib/platform';
import { FileTree } from '../features/files/FileTree';
import { GroupLamp, Lamp, LampLine } from '../features/lamps/Lamp';
import { QueueMark } from '../features/queue/QueueMark';
import { TreeRows } from '../features/trees/TreeRows';
import { VisitNotice } from '../features/visits/VisitNotice';
import { useToDesks } from '../logic/openDesks';
import { describeRow, useClosedGroups, useTreeOpen } from '../logic/projects';
import { useShell } from '../logic/shell';
import { useSidebarMenus } from '../logic/sidebarMenus';
import { useFamily } from '../logic/trees';
import { useUpdate } from '../logic/update';
import { CloseButton } from '../parts/CloseButton';
import { Gliding } from '../parts/Gliding';
import { ProjectStates } from '../parts/ProjectStates';
import { inset } from '../parts/inset';
import { StandingMark } from '../parts/Standing';
import { Unfold } from '../parts/Unfold';
import { ProjectLogo } from '../features/pictures';
import { Icon, IconBtn } from './kit';

interface Props {
  projects: Project[];
  summaries: Map<string, Summary>;
  standings: Map<string, Standing>;
  selected: string | null;
  inert: boolean;
  /** The project whose files are shown below the list. */
  project: Project | undefined;
  file: string | undefined;
  onOpenFile: (path: string) => void;
  onSelect: (id: string) => void;
  onAdd: () => void;
  onEdit: (project: Project) => void;
  onChanged: () => Promise<void>;
  onClose: () => void;
}

/** Projects in at most two levels: groups and what is in them. */
export function Side({
  projects,
  summaries,
  standings,
  selected,
  inert,
  project,
  file,
  onOpenFile,
  onSelect,
  onAdd,
  onEdit,
  onChanged,
  onClose,
}: Props) {
  const { t, language } = useI18n();
  const { openSettings } = useShell();
  const { fresh } = useUpdate();
  const [query, setQuery] = useState('');
  const folded = useClosedGroups();
  const tree = useTreeOpen();
  const hits = filterProjects(projects, query);
  const { home, around } = useFamily();
  const { pinned, groups, depth } = groupProjects(hits, language, (project) => around(project)?.id);
  const menus = useSidebarMenus({ folded, groups, onSelect, onEdit, onChanged, summaries });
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
        current={project.id === selected}
        inUse={project.id === homeId}
        onSelect={() => onSelect(project.id)}
        onDesks={toDesks}
        onEdit={() => onEdit(project)}
        onMenu={(event) => menus.project(event, project)}
      />
      <TreeRows project={project} onSelect={onSelect} onMenu={menus.tree} />
    </Fragment>
  );
  return (
    <nav className="side glass thick" aria-label={t('sidebar.label')} inert={inert}>
      <div className="side-top">
        <strong>{t('sidebar.label')}</strong>
        <IconBtn icon={Plus} label={t('sidebar.add')} onClick={onAdd} />
        <IconBtn
          icon={Settings2}
          label={fresh ? t('update.settings', { version: fresh }) : t('settings.title')}
          data-tour="settings"
          data-news={fresh ?? undefined}
          onClick={() => openSettings('general')}
        />
        <CloseButton label={t('sidebar.close')} className="narrow" onClick={onClose} />
      </div>
      <div className="find" data-tour="find">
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
      <div className="grow scroll" data-tour="projects" data-quiet-bars>
        {pinned.length > 0 && (
          <section>
            <h2 className="group">
              <Icon of={Pin} /> <span>{t('sidebar.pinned')}</span>
            </h2>
            <Gliding flock="projects">{pinned.map(row)}</Gliding>
          </section>
        )}
        {groups.map((group) => {
          // While searching every hit is visible, even in a folded group.
          const open = query !== '' || !folded.isClosed(group.name);
          return (
            <section key={group.name}>
              <h2 onContextMenu={(event) => menus.group(event, group)}>
                <button type="button" className="group" aria-expanded={open} onClick={() => folded.toggle(group.name)}>
                  <Icon of={open ? ChevronDown : ChevronRight} />
                  <span>{group.name || t('sidebar.no_group')}</span>
                  {!open && <GroupLamp projects={group.projects} />}
                </button>
              </h2>
              <Unfold>{open && <Gliding flock="projects">{group.projects.map(row)}</Gliding>}</Unfold>
            </section>
          );
        })}
        {projects.length > 0 && hits.length === 0 && <p className="hint">{t('sidebar.no_hits', { query })}</p>}
      </div>
      <QueueMark />
      {project && (
        <section className="side-files" data-tour="files" data-open={tree.open || undefined}>
          <h2>
            <button type="button" className="group" aria-expanded={tree.open} onClick={tree.toggle}>
              <Icon of={tree.open ? ChevronDown : ChevronRight} />
              <span>{t('tree.title', { project: project.name })}</span>
            </button>
          </h2>
          <Unfold fills>{tree.open && <FileTree key={project.id} project={project} opened={file} onOpen={onOpenFile} onSelect={onSelect} />}</Unfold>
        </section>
      )}
      <VisitNotice />
    </nav>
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
  onSelect: () => void;
  onDesks: (project: Project) => void;
  onEdit: () => void;
  onMenu: (event: MouseEvent) => void;
}

function Row({ project, summary, around, depth, standing, current, inUse, onSelect, onDesks, onEdit, onMenu }: RowProps) {
  const { t } = useI18n();
  return (
    <li
      className="proj"
      data-key={`project ${project.id}`}
      style={inset(depth)}
      onContextMenu={onMenu}
      data-tour={inUse ? 'project' : undefined}
    >
      <button
        type="button"
        className="side-b"
        aria-current={current || undefined}
        title={project.path}
        onClick={onSelect}
      >
        <ProjectLogo project={project} />
        <span className="who">
          <span className="who-name">
            <span>{project.name}</span>
            {standing && <StandingMark standing={standing} />}
          </span>
          <LampLine project={project}>
            <small className={summary?.error ? '' : 'cut'}>{describeRow(summary, around, t)}</small>
          </LampLine>
          {!around && project.pinned && <small className="cut">{t('project.group')} · {project.group || t('sidebar.no_group')}</small>}
          {summary && <ProjectStates summary={summary} />}
        </span>
        {summary?.error && (
          <span className="marks">
            <span className="tag bad">
              <Icon of={TriangleAlert} />
            </span>
          </span>
        )}
      </button>
      <Lamp project={project} onOpen={onDesks} />
      <IconBtn
        icon={SlidersHorizontal}
        className="more"
        label={t('sidebar.edit', { project: project.name })}
        onClick={onEdit}
      />
    </li>
  );
}
