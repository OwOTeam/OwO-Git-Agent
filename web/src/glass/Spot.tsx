import { Search } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { filterProjects } from '../lib/filter';
import { showWindow } from '../lib/windows';
import { Icon } from './kit';

interface Props {
  projects: Project[];
  onSelect: (id: string) => void;
  onClose: () => void;
}

/** Type a few letters and press Return, as in Spotlight. */
export function Spot({ projects, onSelect, onClose }: Props) {
  const { t } = useI18n();
  const element = useRef<HTMLDialogElement>(null);
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(0);
  const hits = filterProjects(projects, query).slice(0, 12);
  const active = Math.min(index, hits.length - 1);
  useEffect(() => {
    const dialog = element.current!;
    const before = document.activeElement;
    const close = showWindow(dialog);
    dialog.querySelector('input')?.focus();
    return () => {
      close();
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  const choose = (project: Project | undefined) => {
    if (!project) return;
    onSelect(project.id);
    onClose();
  };
  return (
    <dialog
      ref={element}
      className="spot glass thick raised"
      aria-label={t('switcher.title')}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onClick={(event) => {
        // Outside of the panel only the dialog element itself is hit.
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div>
        <div className="find">
          <Icon of={Search} />
          <input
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
