import { Plus } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { useKit } from '../../../../parts/kit';
import { Stage } from '../../../rehearsal/Stage';
import { Asked, dot, Frame, Moving, picture, type SceneProps } from '../parts';
import { change } from '../sample';

/** Looks into a commit, and then goes another way beside the first one. */
export function BranchesScene({ step, beat: moment, still }: SceneProps) {
  const { t } = useI18n();
  const { Button, Field, Files, names } = useKit();
  const beat = still && step > 0 ? 3 : moment;
  const isOpen = step === 0 && beat > 1;
  const main = [dot('a3', t('film.made_amount'), 'a2'), dot('a2', t('film.made_price'), 'a1'), dot('a1', t('film.made_cart'), 'a0'), dot('a0', t('film.made_first'))];
  const now =
    step === 0 || beat < 4
      ? picture('main', main, { main: 'a3' })
      : beat === 4
        ? picture('search', main, { main: 'a3', search: 'a3' })
        : picture('search', [dot('b1', t('film.made_search'), 'a3'), ...main], { main: 'a3', search: 'b1' });
  const fresh = new Set(step === 0 ? (isOpen ? ['a2'] : []) : ['b1']);
  return (
    <Frame view={step ? 'branches' : 'history'} branch={now.branch!}>
      <div className="film-two" data-wide={step ? 'left' : undefined} data-show={isOpen ? 'right' : undefined}>
        <Moving moment={`${step} ${beat}`}>
          {step > 0 && beat < 4 && (
            <div className={names.row}>
              <Field label={t('branch.new_label', { branch: 'main' })}>
                <input className={names.input} readOnly value="search" />
              </Field>
              <span data-at="create"><Button icon={Plus}>{t('branch.create')}</Button></span>
            </div>
          )}
          <Stage picture={now} files={false} marked={fresh} label="" />
        </Moving>
        {step === 0 && (
          <div className="film-detail">
            {isOpen ? (
              <div className="film-in film-facts">
                <h3>{t('film.made_price')}</h3>
                <p className={names.muted}>
                  {t('film.made_you')} · {t('film.made_yesterday')}
                </p>
                <Files
                  label=""
                  files={[change('src/price.ts'), change('src/book.html')]}
                  selected={null}
                  onSelect={() => {}}
                />
              </div>
            ) : (
              <p className={`film-nothing ${names.muted}`}>{t('history.commits')}: 4</p>
            )}
          </div>
        )}
      </div>
      {step > 0 && (beat === 2 || beat === 3) && (
        <Asked
          title={t('branch.create_title', { branch: 'search' })}
          line={t('git.branch_text', { start: 'main' })}
          confirm={t('branch.create_switch', { branch: 'search' })}
        />
      )}
    </Frame>
  );
}
