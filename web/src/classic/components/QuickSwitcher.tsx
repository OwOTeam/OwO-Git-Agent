import { ShieldCheck } from 'lucide-react';
import type { Project } from '../../api/types';
import { ProjectLogo } from '../../features/pictures';
import { useI18n } from '../../i18n';
import { useSwitcher } from '../../logic/switcher';
import { Dialog } from './ui';

/** Ctrl+K: type a few letters, press Enter. */
export function QuickSwitcher({ projects, onSelect, onClose }: { projects: Project[]; onSelect: (id: string) => void; onClose: () => void }) {
  const { t } = useI18n();
  const { hits, active, query, find, onKeyDown, choose } = useSwitcher(projects, onSelect, onClose);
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
        onChange={(event) => find(event.target.value)}
        onKeyDown={onKeyDown}
      />
      <ul id="switcher-list" className="switcher" role="listbox" aria-label={t('sidebar.label')}>
        {hits.map((hit, at) => (
          <li
            key={hit.id}
            id={`switcher-${hit.id}`}
            role="option"
            aria-selected={at === active}
            onClick={() => choose(hit)}
          >
            {hit.project ? <ProjectLogo project={hit.project} /> : <ShieldCheck className="logo" size={24} aria-hidden />}
            <strong>{hit.name}</strong>
            <span>{hit.detail}</span>
          </li>
        ))}
      </ul>
      {hits.length === 0 && <p className="hint">{t('sidebar.no_hits', { query })}</p>}
    </Dialog>
  );
}
