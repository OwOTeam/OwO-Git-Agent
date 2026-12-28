import { Download, RefreshCw, X } from 'lucide-react';
import type { Pack, PackPlace, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { usePackQuestion } from '../../logic/skillPack';
import { useKit } from '../../parts/kit';
import { Code } from '../code';
import { ToolsQuestion } from './PackTools';
import './pack.css';

interface Props {
  project: Project;
  onClose: () => void;
}

/** Asks whether the agents should get the skill of the program. */
export function PackWindow({ project, onClose }: Props) {
  const { t } = useI18n();
  const { Button, IconButton, Window, names } = useKit();
  const state = usePackQuestion(project, onClose);
  const { pack } = state;
  return (
    <Window
      title={t(state.installed ? 'pack.title' : 'pack.ask')}
      stays
      onClose={onClose}
      footer={
        <>
          {state.installed ? (
            <IconButton icon={X} label={t('common.close')} onClick={onClose} />
          ) : (
            <>
              <Button kind="quiet" disabled={state.busy} onClick={() => void state.refuse(true)}>
                {t('pack.never')}
              </Button>
              <Button disabled={state.busy} onClick={() => void state.refuse(false)}>
                {t('pack.not_here')}
              </Button>
            </>
          )}
          <Button
            kind={state.installed ? undefined : 'primary'}
            icon={state.installed ? RefreshCw : Download}
            busy={state.installing}
            disabled={state.none}
            onClick={() => void state.install()}
          >
            {t(state.installed ? 'common.try_again' : 'skills.install_pack')}
          </Button>
        </>
      }
    >
      {state.installed ? <p>{t('pack.retry_tools')}</p> : <PackQuestion project={project} state={state} />}
      <ToolsQuestion tools={state.tools} policy={project.ai_policy} />
      {!state.installed && pack.data && <PackFiles pack={pack.data} />}
      {!state.installed && <p className={names.muted}>{t('pack.manage_later')}</p>}
    </Window>
  );
}

type State = ReturnType<typeof usePackQuestion>;

/** Where the skill goes, and for whom. */
function PackQuestion({ project, state }: { project: Project; state: State }) {
  const { t } = useI18n();
  const { Loading, Problem, names } = useKit();
  const { pack, places, everywhere } = state;
  return (
    <>
      <p>{t('pack.ask_text')}</p>
      <p className={names.muted}>{t('pack.built_in')}</p>
      <fieldset className="ways">
        <legend className="ways__title">{t('pack.where')}</legend>
        {[false, true].map((all) => (
          <label key={String(all)} className={names.check}>
            <input
              type="radio"
              name="pack-place"
              checked={everywhere === all}
              onChange={() => state.setEverywhere(all)}
            />
            <span className="ways__text">
              <strong>{all ? t('pack.everywhere') : t('pack.here', { project: project.name })}</strong>
              <span className={names.muted}>{t(all ? 'pack.everywhere_hint' : 'pack.here_hint')}</span>
            </span>
          </label>
        ))}
      </fieldset>
      {pack.error && <Problem error={pack.error} onRetry={pack.reload} />}
      {pack.loading && <Loading />}
      {pack.data && (
        <fieldset className="ways">
          <legend className={names.muted}>{t('pack.for')}</legend>
          {places.map((place) => (
            <label key={place.folder} className={names.check}>
              <input type="checkbox" checked={state.isChosen(place)} onChange={() => state.toggle(place)} />
              <Where place={place} pack={pack.data!} everywhere={everywhere} />
            </label>
          ))}
        </fieldset>
      )}
      {!everywhere && pack.data && antigravityGlobalOnly(pack.data) && (
        <p className={names.muted}>{t('pack.antigravity_global')}</p>
      )}
    </>
  );
}

interface WhereProps {
  place: PackPlace;
  pack: Pack;
  everywhere: boolean;
}

/** Who reads it, and the folder it is in. */
export function Where({ place, pack, everywhere }: WhereProps) {
  const { names } = useKit();
  return (
    <span className="ways__text">
      <strong>{place.agents.join(', ')}</strong>
      <span className={`${names.muted} break-anywhere`}>
        {everywhere && '~/'}
        {place.folder}/{pack.name}
      </span>
    </span>
  );
}

/** Antigravity ignores project-level links pointing outside the project. */
export const antigravityGlobalOnly = (pack: Pack) =>
  pack.user.some((place) => place.agents.includes('Antigravity')) &&
  !pack.project.some((place) => place.agents.includes('Antigravity'));

/** Everything that is written to the disk, because it steers the agents. */
export function PackFiles({ pack }: { pack: Pack }) {
  const { t } = useI18n();
  const { Disclose, names } = useKit();
  return (
    <Disclose summary={t('pack.show')}>
      <div className="pack-files">
        {pack.files.map((file) => (
          <section key={file.path} aria-label={file.path}>
            <h3 className={names.mono}>{file.path}</h3>
            <pre className={names.raw} tabIndex={0}>
              <Code text={file.text} path={file.path} />
            </pre>
          </section>
        ))}
      </div>
    </Disclose>
  );
}
