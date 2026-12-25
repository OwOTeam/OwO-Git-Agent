import { CheckCheck, Globe, ShieldCheck } from 'lucide-react';
import type { Submodule } from '../../api/submodules';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useNewest } from '../../logic/submoduleEdits';
import { shortened } from '../../logic/submodules';
import { useKit } from '../../parts/kit';
import { Server } from './parts';
import { Between, title } from './StepView';
import './submodules.css';

/** Says whom it asks, then what is new there, and only then goes to it. */
export function NewestSubmodule({ project, one }: { project: Project; one: Submodule }) {
  const { t } = useI18n();
  const { Button, Window } = useKit();
  const { newest, busy, ask, go, leave } = useNewest(project, one);
  const nothing = newest?.open === newest?.commit;
  return (
    <Window
      title={t('submodules.newest_title', { path: one.path })}
      wide
      stays={busy !== null}
      onClose={leave}
      footer={
        <>
          <Button onClick={leave}>{t(newest && nothing ? 'common.close' : 'common.cancel')}</Button>
          {!newest && (
            <Button kind="primary" busy={busy === 'ask'} onClick={() => void ask()}>
              {t('submodules.newest_ask')}
            </Button>
          )}
          {newest && !nothing && (
            <Button kind="primary" busy={busy === 'go'} onClick={() => void go()}>
              {t('submodules.newest_go')}
            </Button>
          )}
        </>
      }
    >
      {newest ? <Found newest={newest} nothing={nothing} /> : <Asking one={one} />}
    </Window>
  );
}

function Asking({ one }: { one: Submodule }) {
  const { t } = useI18n();
  const { host } = one.address!;
  return (
    <div className="submodules-update">
      <ul className="submodules-facts">
        <li>
          <Globe size={18} aria-hidden />
          <span>{t('submodules.contacts', { hosts: host })}</span>
        </li>
        <li>
          <ShieldCheck size={18} aria-hidden />
          <span>{t('submodules.newest_first')}</span>
        </li>
      </ul>
      <div className="submodule-from">
        <Server address={one.address!} elsewhere={one.elsewhere} />
      </div>
    </div>
  );
}

function Found({ newest, nothing }: { newest: NonNullable<ReturnType<typeof useNewest>['newest']>; nothing: boolean }) {
  const { t } = useI18n();
  const { Empty, Note, names } = useKit();
  const { branch, open, commit, standing } = newest;
  if (nothing) return <Empty icon={CheckCheck} title={t('submodules.newest_none', { branch })} />;
  return (
    <div className="submodules-update">
      <p>
        <strong>{title(newest, t)}</strong>{' '}
        <span className={names.mono} data-copyable>
          {t('submodules.from_to', { from: shortened(open), to: shortened(commit) })}
        </span>
      </p>
      <p className={names.muted}>{t('submodules.newest_text', { branch })}</p>
      {(standing.is === 'older' || standing.is === 'apart') && <Note>{t('submodules.newest_apart')}</Note>}
      <Between walk={newest} />
    </div>
  );
}
