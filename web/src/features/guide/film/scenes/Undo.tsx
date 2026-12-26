import { ArchiveRestore, Check } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { useKit } from '../../../../parts/kit';
import { Stage } from '../../../rehearsal/Stage';
import { Asked, dot, Frame, Moving, picture, Told, type SceneProps } from '../parts';

/** Takes a merge back with the backup from before it, after a question. */
export function UndoScene({ beat }: SceneProps) {
  const { t } = useI18n();
  const { Button, Card, names } = useKit();
  const isAsked = beat === 2 || beat === 3;
  const isBack = beat > 3;
  const base = dot('a1', t('film.made_price'));
  const old = [dot('b2', t('film.made_faster'), 'b1'), dot('a2', t('film.made_dark'), 'a1'), dot('b1', t('film.made_search'), 'a1'), base];
  const now = isBack ? picture('main', old, { main: 'a2', search: 'b2' }) : picture('main', [dot('m1', t('film.made_merge'), 'a2', 'b2'), ...old], { main: 'm1', search: 'b2' });
  return (
    <Frame view="branches">
      <div className="film-two" data-wide="even">
        <Moving moment={String(isBack)}>
          <Stage picture={now} files={false} marked={new Set(isBack ? ['a2'] : ['m1'])} label="" />
        </Moving>
        <div className="film-detail">
          <Card title={t('backup.title')}>
            <div className="film-backup">
              <ArchiveRestore size={20} aria-hidden />
              <p>
                {t('backup.before_merge')} main
                <small className={names.muted}>{t('film.made_minutes')}</small>
              </p>
              <span data-at="restore">
                <Button disabled={isBack}>{t('backup.restore')}</Button>
              </span>
            </div>
          </Card>
          {isBack && <Told icon={Check}>{t('backup.restored')}</Told>}
        </div>
      </div>
      {isAsked && (
        <Asked
          title={t('backup.restore_title')}
          line={t('backup.restore_text', { branch: 'main', subject: t('film.made_dark') })}
          confirm={t('backup.restore')}
        />
      )}
    </Frame>
  );
}
