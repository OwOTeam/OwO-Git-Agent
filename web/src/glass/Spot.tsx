import { Boxes, Search, ShieldCheck } from 'lucide-react';
import type { Project } from '../api/types';
import { ProjectLogo } from '../features/pictures';
import { useI18n } from '../i18n';
import { useSidebarSwitch } from '../logic/sidebarMenus';
import { Labels } from '../parts/Labels';
import { useModal } from '../parts/useModal';
import { Icon, Loading, Problem } from './kit';

interface Props {
  projects: Project[];
  onSelect: (id: string) => void;
  onClose: () => void;
}

/** Type a few letters and press Return, as in Spotlight. */
export function Spot({ projects, onSelect, onClose }: Props) {
  const { t } = useI18n();
  const modal = useModal({ onClose });
  const { hits, active, query, find, onKeyDown, choose, parts } = useSidebarSwitch(projects, onSelect, onClose);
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
            onChange={(event) => find(event.target.value)}
            onKeyDown={onKeyDown}
          />
        </div>
        <ul id="spot-list" role="listbox" aria-label={t('sidebar.label')}>
          {hits.map((hit, at) => (
            <li
              key={hit.id}
              id={`spot-${hit.id}`}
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
              <small>{hit.info && <>{hit.info} · </>}{hit.detail}</small>
            </li>
          ))}
        </ul>
        {parts.error && <Problem error={parts.error} onRetry={parts.reload} />}
        {parts.loading && !hits.length && <Loading />}
        {!parts.loading && !parts.error && hits.length === 0 && <p className="hint">{t('sidebar.no_hits', { query })}</p>}
      </div>
    </dialog>
  );
}
