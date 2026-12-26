import { useI18n } from '../../../../i18n';
import { useKit } from '../../../../parts/kit';
import { Stage } from '../../../rehearsal/Stage';
import { dot, Frame, Moving, picture, type SceneProps } from '../parts';
import { change } from '../sample';

/** Looks into a commit, and then goes another way beside the first one. */
export function BranchesScene({ step, beat }: SceneProps) {
  const { t } = useI18n();
  const { Files, names } = useKit();
  const isOpen = step === 0 && beat > 1;
  const main = [dot('a3', t('film.made_amount'), 'a2'), dot('a2', t('film.made_price'), 'a1'), dot('a1', t('film.made_cart'), 'a0'), dot('a0', t('film.made_first'))];
  const now =
    step === 0 || beat === 0
      ? picture('main', main, { main: 'a3' })
      : beat === 1
        ? picture('search', main, { main: 'a3', search: 'a3' })
        : beat === 2
          ? picture('search', [dot('b1', t('film.made_search'), 'a3'), ...main], { main: 'a3', search: 'b1' })
          : picture('search', [dot('b2', t('film.made_faster'), 'b1'), dot('a4', t('film.made_dark'), 'a3'), dot('b1', t('film.made_search'), 'a3'), ...main], { main: 'a4', search: 'b2' });
  const fresh = new Set(step === 0 ? (isOpen ? ['a2'] : []) : ['b1', 'b2']);
  return (
    <Frame view={step ? 'branches' : 'history'} branch={now.branch!}>
      <div className="film-two" data-wide={step ? 'left' : undefined} data-show={isOpen ? 'right' : undefined}>
        <Moving moment={`${step} ${beat}`}>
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
    </Frame>
  );
}
