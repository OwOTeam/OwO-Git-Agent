import { useState, type KeyboardEvent } from 'react';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { filterProjects } from '../lib/filter';
import { useShell } from './shell';

interface Hit {
  id: string;
  name: string;
  detail: string;
  project?: Project;
}

/** Ctrl+K keeps projects first. Permissions can also be found by what they do. */
export function useSwitcher(projects: Project[], onSelect: (id: string) => void, onClose: () => void) {
  const { t } = useI18n();
  const { openSettings } = useShell();
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(0);
  const hits: Hit[] = filterProjects(projects, query).slice(0, 12).map((project) => ({
    id: project.id, name: project.name, detail: project.path, project,
  }));
  const name = t('permissions.open');
  const detail = `${t('settings.title')} → ${t('settings.permissions')}`;
  const words = [name, detail, t('permissions.cloud'), t('permissions.tasks')].join(' ').toLowerCase();
  const search = query.trim().toLowerCase();
  // A single letter often names several projects. Only show the shortcut then if none match.
  const matches = search.split(/\s+/).every((part) => words.includes(part));
  const shortcut = { id: 'permissions', name, detail };
  if (search === t('settings.permissions').toLowerCase()) hits.unshift(shortcut);
  else if (matches && (search.length !== 1 || !hits.length)) hits.push(shortcut);
  const active = Math.min(index, hits.length - 1);
  const choose = (hit: Hit | undefined) => {
    if (!hit) return;
    if (hit.project) onSelect(hit.id);
    else openSettings('permissions');
    onClose();
  };
  return {
    query, hits, active, choose,
    find: (value: string) => {
      setQuery(value);
      setIndex(0);
    },
    onKeyDown: (event: KeyboardEvent<HTMLInputElement>) => {
      const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
      if (step && hits.length) {
        event.preventDefault();
        const next = (active + step + hits.length) % hits.length;
        setIndex(next);
        event.currentTarget.closest('dialog')?.querySelectorAll('[role=option]')[next]?.scrollIntoView({ block: 'nearest' });
      }
      if (event.key === 'Enter') choose(hits[active]);
    },
  };
}
