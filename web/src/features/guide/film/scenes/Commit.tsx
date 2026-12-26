import { Plus } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { useKit } from '../../../../parts/kit';
import { Stage } from '../../../rehearsal/Stage';
import { dot, Frame, Moving, picture, type SceneProps } from '../parts';
import { DIFF, FILES, TOUCHED } from '../sample';

/** Opens a file, stages all of them, writes a sentence and commits. */
export function CommitScene({ step, beat, still }: SceneProps) {
  const { t } = useI18n();
  const { Button, Diff, Files, IconButton, names } = useKit();
  const isOpen = step > 0 || beat > 1;
  const isStaged = step > 0 && beat > 1;
  const isAsked = step > 0 && beat > 3;
  const isDone = step > 0 && beat > 4;
  const old = [dot('a2', t('film.made_price'), 'a1'), dot('a1', t('film.made_cart'), 'a0'), dot('a0', t('film.made_first'))];
  const before = picture('main', old, { main: 'a2' }, TOUCHED);
  const after = picture('main', [dot('a3', t('film.made_amount'), 'a2'), ...old], { main: 'a3' });
  const list = (
    <Files
      label=""
      files={FILES}
      selected={isOpen ? DIFF.path : null}
      onSelect={() => {}}
      actions={isStaged ? undefined : (file) => <IconButton icon={Plus} label={file.path} onClick={() => {}} />}
    />
  );
  return (
    <Frame view="changes">
      {isAsked ? (
        <Moving moment={String(isDone)} className="film-ask">
          <h3>{t('commit.title', { branch: 'main' })}</h3>
          <Stage picture={isDone ? after : before} files marked={new Set(isDone ? ['a3'] : [])} target={isDone ? 'a3' : undefined} label="" />
        </Moving>
      ) : (
        <div className="film-two" data-show={isOpen && step === 0 ? 'right' : undefined}>
          <Moving moment={String(isStaged)} className="film-changes">
            <h3>
              {t('changes.unstaged')} <span className={names.muted}>{isStaged ? 0 : 3}</span>
              <span className="film-end" data-at="stage">
                <Button kind="quiet" disabled={isStaged}>
                  {t('changes.stage_all')}
                </Button>
              </span>
            </h3>
            {!isStaged && list}
            <h3>
              {t('changes.staged')} <span className={names.muted}>{isStaged ? 3 : 0}</span>
            </h3>
            {isStaged && list}
            <div className="film-message">
              <p data-empty={!isStaged || undefined}>
                {isStaged ? <span className={still ? undefined : 'film-typed'}>{t('film.made_amount')}</span> : t('commit.placeholder')}
              </p>
              <span data-at="commit">
                <Button kind="primary" disabled={!isStaged}>
                  {t(isStaged ? 'commit.button' : 'commit.button_none', { count: 3 })}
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
      )}
    </Frame>
  );
}
