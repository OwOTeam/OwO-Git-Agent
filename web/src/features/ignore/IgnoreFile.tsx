import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useIgnoreFile } from '../../logic/ignore';
import { useKit } from '../../parts/kit';
import { Groups } from '../Groups';
import './ignore.css';

/** Asks how much is ignored and where the rule goes, and shows what that changes. */
export function IgnoreFile({ project, path, onClose }: { project: Project; path: string; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Field, Loading, Problem, Window, names } = useKit();
  const state = useIgnoreFile(project, path, onClose);
  const { choices, place, rule, trial, groups } = state;
  return (
    <Window
      title={t('ignore.file_title', { name: path.split('/').at(-1)! })}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t('common.cancel')}</Button>
          <Button kind="primary" busy={state.busy} disabled={!trial.data || Boolean(trial.error)} onClick={() => void state.save()}>
            {t('ignore.do')}
          </Button>
        </>
      }
    >
      {choices.error && <Problem error={choices.error} onRetry={choices.reload} />}
      {choices.loading && <Loading />}
      {place && rule && (
        <div className={names.stack}>
          <fieldset className="ways">
            <legend>{t('ignore.scope')}</legend>
            {place.rules.map((one) => (
              <label key={one.scope} className={names.check}>
                <input type="radio" name="scope" checked={one === rule} onChange={() => state.setScope(one.scope)} />
                <span className="ways__text">
                  <strong>{t(`ignore.scope_${one.scope}`)}</strong>
                  <span className={`${names.muted} ${names.mono}`}>{one.rule}</span>
                </span>
              </label>
            ))}
          </fieldset>
          <Field label={t('ignore.where')} hint={t(`ignore.${place.place}_text`)}>
            <select className={names.input} value={state.index} onChange={(event) => state.setIndex(Number(event.target.value))}>
              {choices.data!.map((one, index) => (
                <option key={one.place + one.path} value={index}>
                  {one.place === 'project' ? one.path : t(`ignore.${one.place}`)}
                </option>
              ))}
            </select>
          </Field>
          <div aria-live="polite" className={names.stack}>
            {trial.error && <Problem error={trial.error} onRetry={trial.reload} />}
            {trial.loading && <Loading label={t('ignore.checking')} />}
            {groups && <Groups groups={groups} />}
            {groups?.length === 0 && <p className={names.muted}>{t('ignore.agree_none')}</p>}
          </div>
        </div>
      )}
    </Window>
  );
}
