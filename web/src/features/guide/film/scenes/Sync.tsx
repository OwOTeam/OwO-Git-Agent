import { ArrowDownToLine, ArrowUpFromLine, Check, ChevronDown, RefreshCw } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { useShell } from '../../../../logic/shell';
import { useKit } from '../../../../parts/kit';
import { Stage } from '../../../rehearsal/Stage';
import { dot, Frame, Moving, picture, Told, type SceneProps } from '../parts';

const SYNC_ICONS = { fetch: RefreshCw, pull: ArrowDownToLine, push: ArrowUpFromLine } as const;
const SYNC_ACTIONS = ['fetch', 'pull', 'push'] as const;

/** A pull and a push. Both show what they would do, and wait for an answer. */
export function SyncScene({ step, beat, still }: SceneProps) {
  const { t } = useI18n();
  const { Button, IconButton, Tag, names } = useKit();
  const { settings } = useShell();
  const glass = settings.interface === 'glass';
  const isPush = step > 0;
  const isAsked = beat > 1 && (beat < 5 || still);
  const isTried = beat > 2;
  const isDone = beat > 4 && !still;
  const old = [dot('a1', t('film.made_cart'), 'a0'), dot('a0', t('film.made_first'))];
  const there = [dot('a3', t('film.made_amount'), 'a2'), dot('a2', t('film.made_price'), 'a1'), ...old];
  const mine = [dot('a4', t('film.made_dark'), 'a3'), ...there];
  const before = picture('main', isPush ? mine : there, {
    main: isPush ? 'a4' : 'a1',
    'origin/main': 'a3',
  });
  const after = isPush ? picture('main', mine, { main: 'a4', 'origin/main': 'a4' }) : picture('main', there, { main: 'a3', 'origin/main': 'a3' });
  const name = isPush ? 'push' : 'pull';
  const fresh = new Set(isPush ? ['a4'] : ['a2', 'a3']);
  // After the pull, what is there now is the start of the push.
  const settled = isDone ? after : before;
  const count = (isPush ? 1 : 2) * (isDone ? 0 : 1);
  const visible = isDone && glass ? 'fetch' : name;
  const actions = glass ? [visible] as const : SYNC_ACTIONS;
  return (
    <Frame
      view="history"
      tools={
        <div className={names.row}>
          {actions.map((action) => (
            <span key={action} data-film-sync={action === visible ? 'shown' : 'beside'} data-at={action}>
              <Button icon={SYNC_ICONS[action]} disabled={action !== 'fetch' && (isDone || action !== name)}>
                {t(`sync.${action}`)}{action === name && count > 0 && ` ${count}`}
              </Button>
            </span>
          ))}
          {glass && <IconButton icon={ChevronDown} label={t('sync.more')} onClick={() => {}} />}
        </div>
      }
    >
      {isAsked ? (
        <Moving moment={String(isTried)} className="film-ask">
          <h3>
            {t(`sync.${name}_title`, { branch: 'main' })}
            {/* Like the rehearsals of the program: which of the two pictures this is */}
            {!still && <Tag>{t(isTried ? 'rehearse.after' : 'rehearse.before')}</Tag>}
          </h3>
          {still ? (
            <div className="film-both">
              {[before, after].map((one, at) => (
                <section key={at}>
                  <h4>{t(at ? 'rehearse.after' : 'rehearse.before')}</h4>
                  <Stage picture={one} files={false} marked={at ? fresh : new Set()} label="" />
                </section>
              ))}
            </div>
          ) : (
            <Stage picture={isTried ? after : before} files={false} marked={isTried || isPush ? fresh : new Set()} label="" />
          )}
          <footer>
            <span className={names.muted}>{isPush ? t('rehearse.private') : t('rehearse.files', { count: 2 })}</span>
            <Button>{t('common.cancel')}</Button>
            <span data-at="go">
              <Button kind="primary">{t(`sync.${name}`)}</Button>
            </span>
          </footer>
        </Moving>
      ) : (
        <>
          <Moving moment={`${step}`}>
            <Stage picture={settled} files={false} marked={new Set()} label="" />
          </Moving>
          {isDone && <Told icon={Check}>{t(isPush ? 'sync.pushed' : 'sync.pulled')}</Told>}
        </>
      )}
    </Frame>
  );
}
