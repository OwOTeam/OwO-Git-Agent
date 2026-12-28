import { Check, Plus } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { useKit } from '../../../../parts/kit';
import { Asked, Frame, Moving, Told, type SceneProps } from '../parts';
import { DIFF, FILES } from '../sample';

/** Opens a file, stages all of them, writes a sentence and commits. Both are asked about first. */
export function CommitScene({ step, beat: moment, still }: SceneProps) {
  const { t } = useI18n();
  const { Button, Diff, Files, IconButton, names } = useKit();
  // Without motion, the end alone would be an empty list. The last question has all of it.
  const beat = still && step > 0 ? 7 : moment;
  const isDone = step > 0 && beat > 7;
  const isOpen = step > 0 ? !isDone : beat > 1;
  const isStaged = step > 0 && beat > 3;
  const count = FILES.length;
  const list = (
    <Files
      label=""
      files={FILES}
      selected={isOpen ? DIFF.path : null}
      onSelect={() => {}}
      actions={isStaged ? undefined : () => <IconButton icon={Plus} label={t('changes.stage')} onClick={() => {}} />}
    />
  );
  const isReady = isStaged && !isDone;
  return (
    <Frame view="changes">
      <div className="film-two" data-show={isOpen && step === 0 ? 'right' : undefined}>
        <Moving moment={`${isStaged} ${isDone}`} className="film-changes">
          <h3>
            {t('changes.unstaged')} <span className={names.muted}>{isStaged ? 0 : count}</span>
            <span className="film-end" data-at="stage">
              <Button icon={Plus} disabled={isStaged}>
                {t('changes.stage_all')}
              </Button>
            </span>
          </h3>
          {!isStaged && list}
          <h3>
            {t('changes.staged')} <span className={names.muted}>{isReady ? count : 0}</span>
          </h3>
          {isReady && list}
          <div className="film-message">
            <p data-empty={!isReady || undefined}>
              {isReady ? <span className={still ? undefined : 'film-typed'}>{t('film.made_amount')}</span> : t('commit.placeholder')}
            </p>
            <span data-at="commit">
              <Button kind="primary" disabled={!isReady}>
                {t(isReady ? 'commit.button' : 'commit.button_none', { count })}
              </Button>
            </span>
          </div>
        </Moving>
        <div className="film-detail">
          {isOpen ? (
            <div className="film-in">
              <h3 className="film-path">{DIFF.path}</h3>
              <Diff diff={DIFF} />
            </div>
          ) : (
            <p className={`film-nothing ${names.muted}`}>{t('changes.nothing_to_show')}</p>
          )}
        </div>
      </div>
      {step > 0 && (beat === 2 || beat === 3) && (
        <Asked title={t('changes.stage_title', { count })} line={t('changes.stage_text')} confirm={t('changes.stage')}>
          <ul className={names.mono}>{FILES.map(({ path }) => <li key={path}>{path}</li>)}</ul>
        </Asked>
      )}
      {step > 0 && (beat === 6 || beat === 7) && (
        <Asked title={t('commit.title', { branch: 'main' })} line={t('film.made_amount')} confirm={t('commit.confirm')}>
          <ul className={names.mono}>{FILES.map(({ path }) => <li key={path}>{path}</li>)}</ul>
        </Asked>
      )}
      {isDone && <Told icon={Check}>{t('commit.done')}</Told>}
    </Frame>
  );
}
