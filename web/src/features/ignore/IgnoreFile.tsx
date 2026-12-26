import type { NewRule } from '../../api/ignore';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useIgnoreFile } from '../../logic/ignore';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import { Groups } from '../Groups';
import './ignore.css';

/** Asks how much is ignored and where the rule goes, and shows what that changes. A folder ends with a slash. */
export function IgnoreFile({ project, path, onClose }: { project: Project; path: string; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Field, Loading, Problem, Window, names } = useKit();
  const state = useIgnoreFile(project, path, onClose);
  const { choices, place, ways, folders, rule, trial, groups } = state;
  const text = (one: NewRule) => (
    <span className="ways__text">
      <strong>{t(`ignore.scope_${one.scope}`)}</strong>
      <span className={`${names.muted} ${names.mono}`}>{one.rule}</span>
    </span>
  );
  return (
    <Window
      title={t('ignore.file_title', { name: path.split('/').filter(Boolean).at(-1)! })}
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
          {path.endsWith('/') ? (
            text(rule)
          ) : (
            <fieldset className="ways">
              <legend>{t('ignore.scope')}</legend>
              {ways.map((one) => (
                <label key={one.scope} className={names.check}>
                  <input type="radio" name="scope" checked={one === rule} onChange={() => state.setScope(one.scope)} />
                  {text(one)}
                </label>
              ))}
            </fieldset>
          )}
          {/* A list that opens, so that the window stays as it is with many folders. */}
          <Unfold>
            {rule.scope === 'folder' && folders.length > 1 && (
              <Field label={t('ignore.which_folder')}>
                <select className={names.input} value={rule.folder!} onChange={(event) => state.setFolder(event.target.value)}>
                  {folders.map((one) => (
                    <option key={one.folder} value={one.folder!}>
                      {one.folder}
                    </option>
                  ))}
                </select>
              </Field>
            )}
          </Unfold>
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
