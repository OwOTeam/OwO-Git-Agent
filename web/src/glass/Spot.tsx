import { Search } from 'lucide-react';
import { useState } from 'react';
import type { Project } from '../api/types';
import { ProjectLogo } from '../features/pictures';
import { useI18n } from '../i18n';
import { filterProjects } from '../lib/filter';
import { useModal } from '../parts/useModal';
import { Icon } from './kit';

interface Props {
  projects: Project[];
  onSelect: (id: string) => void;
  onClose: () => void;
}

/** Type a few letters and press Return, as in Spotlight. */
export function Spot({ projects, onSelect, onClose }: Props) {
  const { t } = useI18n();
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(0);
  const hits = filterProjects(projects, query).slice(0, 12);
  const active = Math.min(index, hits.length - 1);
  const modal = useModal({ onClose });
  const choose = (project: Project | undefined) => {
    if (!project) return;
    onSelect(project.id);
    onClose();
  };
  return (
    <dialog
      {...modal}
      className="spot glass thick raised"
      aria-label={t('switcher.title')}
    >
      <div>
        <div className="find">
          <Icon of={Search} />
          <input
            data-focus
            role="combobox"
            aria-expanded
            aria-controls="spot-list"
            aria-activedescendant={hits[active] && `spot-${hits[active].id}`}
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
        </div>
        <ul id="spot-list" role="listbox" aria-label={t('sidebar.label')}>
          {hits.map((project, at) => (
            <li
              key={project.id}
              id={`spot-${project.id}`}
              role="option"
              aria-selected={at === active}
              onClick={() => choose(project)}
            >
              <ProjectLogo project={project} />
              <strong>{project.name}</strong>
              <small>{project.path}</small>
            </li>
          ))}
        </ul>
        {hits.length === 0 && <p className="hint">{t('sidebar.no_hits', { query })}</p>}
      </div>
    </dialog>
  );
}
