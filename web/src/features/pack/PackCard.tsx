import { Check, Download, Pencil, RefreshCw, Replace } from 'lucide-react';
import type { AiPolicy, Pack, PackPlace, PackState } from '../../api/types';
import { useI18n } from '../../i18n';
import { usePack } from '../../logic/skillPack';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import type { Look } from '../../parts/results';
import { Tick } from '../../parts/Tick';
import { ToolsList } from './PackTools';
import { PackFiles, Where, antigravityGlobalOnly } from './PackWindow';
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
  /** What the project allows. */
  policy: AiPolicy | undefined;
  /** The list of all skills shows it, too. */
  onChanged: () => void;
}

/** In the settings: the skill that comes with the program, and where it is. */
export function PackCard({ project, policy, onChanged }: Props) {
  const { t } = useI18n();
  const { settings, saveSettings } = useShell();
  const { Card, Loading, Problem, names } = useKit();
  const state = usePack(project);
  const { data, error, reload } = state.pack;
  const { everywhere } = state;
  const wanted = (project ? data?.project : data?.user) ?? [];
  // With the switch on, a project needs nothing of its own, and without it
  // there is nothing to say about the home folder.
  const places = !!project === everywhere ? wanted.filter((place) => place.state !== 'missing') : wanted;
  return (
    <Card title={t('pack.title')}>
      <p>{t('pack.text')}</p>
      {error && <Problem error={error} onRetry={reload} />}
      {!data && !error && <Loading />}
      {data?.user.length === 0 && <p className={names.muted}>{t('skills.missing_agents')}</p>}
      {data && data.user.length > 0 && (
        <label className={`${names.check} pack-switch`}>
          <span className="ways__text">
            <strong>{t('pack.everywhere')}</strong>
            <span className={names.muted}>{t(everywhere ? 'pack.everywhere_on' : 'pack.everywhere_hint')}</span>
          </span>
          <Tick
            type="checkbox"
            role="switch"
            className="switch"
            checked={everywhere}
            busy={state.busy !== null}
            onChange={(event) => void state.switchEverywhere(event.target.checked).then(onChanged)}
          />
        </label>
      )}
      {/* Nobody is asked while it is there for all projects. */}
      {data && !everywhere && (
        <label className={`${names.check} pack-offer`}>
          {t('pack.global_offer')}
          <input
            type="checkbox"
            role="switch"
            className="switch"
            checked={settings.offer_skill_pack}
            onChange={(event) => void saveSettings({ offer_skill_pack: event.target.checked })}
          />
        </label>
      )}
      <ToolsList policy={policy} />
      {data && places.length > 0 && (
        <>
          {project && <h3 className="pack-title">{t('pack.only_here')}</h3>}
          <ul className="pack-places" aria-label={t('pack.title')}>
            {places.map((place) => (
              <li key={place.folder}>
                <Place place={place} pack={data} everywhere={!project} state={state} onChanged={onChanged} />
              </li>
            ))}
          </ul>
        </>
      )}
      {data && project && !everywhere && antigravityGlobalOnly(data) && (
        <p className={names.muted}>{t('pack.antigravity_global')}</p>
      )}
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
  const { Button, Tag, names } = useKit();
  const { busy } = state;
  const agents = place.agents.join(', ');
  const hint = hintOf(place);
  const install = () => state.install([place.folder]).then(onChanged);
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
              icon={Replace}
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
              onClick={() => void state.remove(place).then(onChanged)}
            >
              {t('pack.remove')}
            </Button>
          )}
        </div>
      </div>
      {hint && <p className={names.muted}>{t(hint)}</p>}
    </>
  );
}

function hintOf({ state, linked }: PackPlace): string | null {
  if (state === 'missing') return null;
  if (state === 'edited') return linked ? 'pack.hint_edited_shared' : 'pack.hint_edited';
  if (state === 'newer') return 'pack.hint_newer';
  if (linked) return null;
  return state === 'older' ? 'pack.hint_older' : 'pack.hint_copy';
}
