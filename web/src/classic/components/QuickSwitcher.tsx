import { Boxes, ShieldCheck } from 'lucide-react';
import type { Project } from '../../api/types';
import { ProjectLogo } from '../../features/pictures';
import { useI18n } from '../../i18n';
import { useSidebarSwitch } from '../../logic/sidebarMenus';
import { Labels } from '../../parts/Labels';
import { Dialog, Loading, Problem } from './ui';

/** Ctrl+K: type a few letters, press Enter. */
export function QuickSwitcher({ projects, onSelect, onClose }: { projects: Project[]; onSelect: (id: string) => void; onClose: () => void }) {
  const { t } = useI18n();
  const { hits, active, query, find, onKeyDown, choose, parts } = useSidebarSwitch(projects, onSelect, onClose);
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
            {hit.unlisted ? <Boxes className="logo" size={24} aria-hidden /> :
              hit.project ? <ProjectLogo project={hit.project} /> : <ShieldCheck className="logo" size={24} aria-hidden />}
            <strong>
              {hit.name}
              {hit.branch && <Labels labels={[{ kind: 'branch', name: hit.branch, current: false }]} />}
            </strong>
            <span>{hit.info && <>{hit.info} · </>}{hit.detail}</span>
          </li>
        ))}
      </ul>
      {parts.error && <Problem error={parts.error} onRetry={parts.reload} />}
      {parts.loading && !hits.length && <Loading />}
      {!parts.loading && !parts.error && hits.length === 0 && <p className="hint">{t('sidebar.no_hits', { query })}</p>}
    </Dialog>
  );
}
