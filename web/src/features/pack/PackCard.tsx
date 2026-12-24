import { Check, Download, Pencil, RefreshCw } from 'lucide-react';
import type { Pack, PackPlace, PackState } from '../../api/types';
import { useI18n } from '../../i18n';
import { usePack } from '../../logic/skillPack';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import type { Look } from '../../parts/results';
import { PackFiles, Where } from './PackWindow';
import './pack.css';

const LOOKS: Record<PackState, Partial<Look>> = {
  missing: { tone: 'plain' },
  current: { tone: 'good', icon: Check },
  older: { tone: 'warning', icon: RefreshCw },
  newer: { tone: 'plain' },
  edited: { tone: 'plain', icon: Pencil },
};

interface Props {
  /** Empty for all projects. */
  project: string;
  /** The list of all skills shows it, too. */
  onChanged: () => void;
}

/** In the settings: the skill that comes with the program, and where it is. */
export function PackCard({ project, onChanged }: Props) {
  const { t } = useI18n();
  const { settings, saveSettings } = useShell();
  const { Card, Loading, Problem, names } = useKit();
  const state = usePack(project);
  const { data, error, reload } = state.pack;
  const places = (project ? data?.project : data?.user) ?? [];
  const covered = project && data?.user.some((place) => place.state !== 'missing');
  return (
    <Card title={t('pack.title')}>
      <p>{t('pack.text')}</p>
      {error && <Problem error={error} onRetry={reload} />}
      {!data && !error && <Loading />}
      {data && places.length === 0 && <p className={names.muted}>{t('skills.no_agents')}</p>}
      {covered && <p className={names.muted}>{t('pack.covered')}</p>}
      {data && (
        <ul className="pack-places" aria-label={t('pack.title')}>
          {places.map((place) => (
            <li key={place.folder}>
              <Place place={place} pack={data} everywhere={!project} state={state} onChanged={onChanged} />
            </li>
          ))}
        </ul>
      )}
      <label className={names.check}>
        <input
          type="checkbox"
          role="switch"
          className="switch"
          checked={settings.offer_skill_pack}
          onChange={(event) => void saveSettings({ offer_skill_pack: event.target.checked })}
        />
        {t('pack.offer')}
      </label>
      {data && <PackFiles pack={data} />}
    </Card>
  );
}

interface PlaceProps {
  place: PackPlace;
  pack: Pack;
  everywhere: boolean;
  state: ReturnType<typeof usePack>;
  onChanged: () => void;
}

function Place({ place, pack, everywhere, state, onChanged }: PlaceProps) {
  const { t } = useI18n();
  const { settings, saveSettings } = useShell();
  const { Button, Tag, names } = useKit();
  const { busy } = state;
  const agents = place.agents.join(', ');
  const explained = place.state === 'edited' || place.state === 'newer' || place.state === 'older';
  const install = () => state.install([place.folder]).then(onChanged);
  const remove = async () => {
    if (!(await state.remove(place))) return;
    onChanged();
    // Whoever takes it away everywhere does not want to be asked in the next project.
    const others = pack.user.some((other) => other.folder !== place.folder && other.state !== 'missing');
    if (everywhere && !others && settings.offer_skill_pack) await saveSettings({ offer_skill_pack: false });
  };
  return (
    <>
      <div className="pack-place">
        <Where place={place} pack={pack} everywhere={everywhere} />
        <div className="pack-place__side">
          <Tag {...LOOKS[place.state]}>{t(`pack.state_${place.state}`)}</Tag>
          {(place.state === 'missing' || place.state === 'older') && (
            <Button
              icon={place.state === 'older' ? RefreshCw : Download}
              busy={busy === `install:${place.folder}`}
              disabled={busy !== null}
              label={t(`pack.${place.state === 'older' ? 'update' : 'install'}_label`, { agents })}
              onClick={() => void install()}
            >
              {t(place.state === 'older' ? 'pack.update' : 'skills.install')}
            </Button>
          )}
          {place.state === 'edited' && (
            <Button
              busy={busy === `install:${place.folder}`}
              disabled={busy !== null}
              label={t('pack.replace_label', { agents })}
              onClick={() => void state.replace(place).then(onChanged)}
            >
              {t('pack.replace')}
            </Button>
          )}
          {place.state !== 'missing' && (
            <Button
              kind="remove"
              busy={busy === `remove:${place.folder}`}
              disabled={busy !== null}
              label={t('pack.remove_label', { agents })}
              onClick={() => void remove()}
            >
              {t('pack.remove')}
            </Button>
          )}
        </div>
      </div>
      {explained && <p className={names.muted}>{t(`pack.hint_${place.state}`)}</p>}
    </>
  );
}
