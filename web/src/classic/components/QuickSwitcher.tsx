import { useState } from 'react';
import type { Project } from '../../api/types';
import { ProjectLogo } from '../../features/pictures';
import { useI18n } from '../../i18n';
import { filterProjects } from '../../lib/filter';
import { Dialog } from './ui';

/** Ctrl+K: type a few letters, press Enter. */
export function QuickSwitcher({ projects, onSelect, onClose }: { projects: Project[]; onSelect: (id: string) => void; onClose: () => void }) {
  const { t } = useI18n();
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(0);
  const hits = filterProjects(projects, query).slice(0, 12);
  const active = Math.min(index, hits.length - 1);
  const choose = (project: Project | undefined) => {
    if (!project) return;
    onSelect(project.id);
    onClose();
  };
  return (
    <Dialog title={t('switcher.title')} size="small" onClose={onClose}>
      <input
        data-focus
        className="input"
        role="combobox"
        aria-expanded
        aria-controls="switcher-list"
        aria-activedescendant={hits[active] && `switcher-${hits[active].id}`}
        aria-label={t('sidebar.search')}
        placeholder={t('sidebar.search')}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          setIndex(0);
        }}
        onKeyDown={(event) => {
          const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
          if (step && hits.length) {
            event.preventDefault();
            setIndex((active + step + hits.length) % hits.length);
          }
          if (event.key === 'Enter') choose(hits[active]);
        }}
      />
      <ul id="switcher-list" className="switcher" role="listbox" aria-label={t('sidebar.label')}>
        {hits.map((project, at) => (
          <li
            key={project.id}
            id={`switcher-${project.id}`}
            role="option"
            aria-selected={at === active}
            onClick={() => choose(project)}
          >
            <ProjectLogo project={project} />
            <strong>{project.name}</strong>
            <span>{project.path}</span>
          </li>
        ))}
      </ul>
      {hits.length === 0 && <p className="hint">{t('sidebar.no_hits', { query })}</p>}
    </Dialog>
  );
}
