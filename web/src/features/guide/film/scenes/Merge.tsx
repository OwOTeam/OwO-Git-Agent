import { Check, FlaskConical, GitMerge, GitPullRequestArrow, ShieldCheck } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { useKit } from '../../../../parts/kit';
import { Stage } from '../../../rehearsal/Stage';
import { dot, Frame, Moving, picture, Told, type SceneProps } from '../parts';

/** Tries a merge on a copy, and then lets the user choose between the two ways. */
export function MergeScene({ step, beat, still }: SceneProps) {
  const { t } = useI18n();
  const { Button, Card, Tag, names } = useKit();
  const base = dot('a1', t('film.made_price'));
  const [dark, search, faster] = [dot('a2', t('film.made_dark'), 'a1'), dot('b1', t('film.made_search'), 'a1'), dot('b2', t('film.made_faster'), 'b1')];
  const before = picture('main', [faster, dark, search, base], { main: 'a2', search: 'b2' });
  const merged = picture('main', [dot('m1', t('film.made_merge'), 'a2', 'b2'), faster, dark, search, base], { main: 'm1', search: 'b2' });
  const rebased = picture('main', [{ ...dot('a9', t('film.made_dark'), 'b2'), from: 'a2' }, faster, search, base], { main: 'a9', search: 'b2' });
  const isCopied = beat > 0;
  const isTried = beat > 1;
  if (step === 0) {
    return (
      <Frame view="branches">
        <div className="film-copies">
          <section>
            <h3>
              {t('film.mine')}{' '}
              <Tag tone="good" icon={ShieldCheck}>
                {t('film.untouched')}
              </Tag>
            </h3>
            <Stage picture={before} files={false} marked={new Set()} label="" />
          </section>
          {isCopied && (
            <section className="film-copy">
              <h3>
                {t('film.copy')}{' '}
                <Tag tone="active" icon={FlaskConical}>
                  {t('film.tried')}
                </Tag>
              </h3>
              {/* It moves by itself: both have the same commits, and those of the original stay. */}
              <Moving moment={String(isTried)}>
                <Stage picture={isTried ? merged : before} files={false} marked={new Set(isTried ? ['m1'] : [])} label="" />
              </Moving>
            </section>
          )}
        </div>
      </Frame>
    );
  }
  const isDone = beat > 1 && !still;
  if (isDone) {
    return (
      <Frame view="branches">
        <Moving moment="done" className="film-ask">
          <div className="film-in">
            <Stage picture={merged} files={false} marked={new Set(['m1'])} label="" />
          </div>
          <Told icon={Check}>{t('integrate.done', { source: 'search', target: 'main' })}</Told>
        </Moving>
      </Frame>
    );
  }
  return (
    <Frame view="branches">
      <div className="film-ways">
        {(['merge', 'rebase'] as const).map((way) => (
          <div key={way} className="film-in film-way" data-best={way === 'merge' || undefined}>
            <Card
              title={t(`strategy.${way}`)}
              mark={
                way === 'merge' && (
                  <Tag tone="current" icon={Check}>
                    {t('integrate.recommended')}
                  </Tag>
                )
              }
            >
              <Stage picture={way === 'merge' ? merged : rebased} files={false} marked={new Set(way === 'merge' ? ['m1'] : ['a9'])} label="" />
              <p className={names.muted}>{t('integrate.no_conflicts')}</p>
              <span data-at={way === 'merge' ? 'choose' : undefined}>
                <Button kind={way === 'merge' ? 'primary' : undefined} icon={way === 'merge' ? GitMerge : GitPullRequestArrow}>
                  {t(`integrate.start_${way}`)}
                </Button>
              </span>
            </Card>
          </div>
        ))}
      </div>
    </Frame>
  );
}
