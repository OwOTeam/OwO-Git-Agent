import { CheckCheck, Globe, HardDrive, RefreshCw, ShieldCheck } from 'lucide-react';
import type { Submodule, Updated } from '../../api/submodules';
import type { Project } from '../../api/types';
import { useI18n, type Translate } from '../../i18n';
import { shortened, useUpdateSubmodules } from '../../logic/submodules';
import { useKit } from '../../parts/kit';
import { WindowTransfer } from '../transfer/TransferCard';
import { Origin, reasonOf } from './parts';
import './submodules.css';

interface Props {
  project: Project;
  /** Null for all that should follow the project. */
  paths: string[] | null;
  /** Leads to the list afterwards. */
  back: boolean;
}

/** Says what happens to each submodule, and which servers are contacted. */
export function UpdateSubmodules({ project, paths, back }: Props) {
  const { t } = useI18n();
  const { Button, Empty, Loading, Note, Problem, Window } = useKit();
  const state = useUpdateSubmodules(project, paths, back);
  const { list, ready, stuck, failed, hosts, busy } = state;
  const some = ready.length > 0;
  return (
    <Window
      title={t('submodules.update_title')}
      wide
      stays={busy}
      onClose={state.leave}
      footer={
        some && (
          <>
            {!busy && <Button onClick={state.leave}>{t('common.cancel')}</Button>}
            <Button
              kind={failed.length ? undefined : 'primary'}
              icon={failed.length ? RefreshCw : undefined}
              busy={busy}
              onClick={() => void state.go()}
            >
              {failed.length ? t('common.try_again') : t('submodules.go', { count: ready.length })}
            </Button>
          </>
        )
      }
    >
      <div className="submodules-update">
        <WindowTransfer project={project.id} kind="submodule" busy={busy} />
        {state.changed && <Note>{t('submodules.changed')}</Note>}
        {!list.data && (list.error ? <Problem error={list.error} onRetry={list.reload} /> : <Loading />)}
        {list.data && !some && !stuck.length && <Empty icon={CheckCheck} title={t('submodules.all_noted')} />}
        {some && (
          <>
            <ul className="submodules-facts">
              <li>
                {hosts.length ? <Globe size={18} aria-hidden /> : <HardDrive size={18} aria-hidden />}
                <span>{hosts.length ? t('submodules.contacts', { hosts: hosts.join(', ') }) : t('submodules.no_contact')}</span>
              </li>
              <li>
                <ShieldCheck size={18} aria-hidden />
                <span>{t('submodules.safe')}</span>
              </li>
            </ul>
            <ul className="submodules-list" aria-label={t('submodules.title')}>
              {ready.map((one) => (
                <Row key={one.path} one={one} failed={failed.find(({ path }) => path === one.path)} />
              ))}
            </ul>
          </>
        )}
        {stuck.length > 0 && (
          <section>
            <h3>{t('submodules.stuck')}</h3>
            <ul className="submodules-list" aria-label={t('submodules.stuck')}>
              {stuck.map((one) => (
                <li key={one.path}>
                  <h4 data-copyable>{one.path}</h4>
                  <p data-copyable>{reasonOf(one, t)}</p>
                </li>
              ))}
            </ul>
          </section>
        )}
      </div>
    </Window>
  );
}

function whatHappens({ standing, noted, open }: Submodule, t: Translate) {
  const places = { from: shortened(open), to: shortened(noted) };
  if (standing.is === 'older' || standing.is === 'newer') {
    return t(`submodules.will_${standing.is}`, { ...places, count: standing.by });
  }
  if (standing.is === 'apart') return t('submodules.will_apart', { ...places, count: standing.extra });
  return t(`submodules.will_${standing.is}`, places);
}

function Row({ one, failed }: { one: Submodule; failed: Updated | undefined }) {
  const { t } = useI18n();
  const { Disclose, names } = useKit();
  // Without a contact, the address changes nothing and is only in the list.
  const asked = one.contact || one.offered;
  const refused = failed?.error === 'submodule_refused';
  return (
    <li>
      <h4 data-copyable>{one.path}</h4>
      <p data-copyable>{whatHappens(one, t)}</p>
      {asked && <Origin one={one} />}
      {failed && (
        <div className="submodule-failed" role="alert">
          <p>{t(refused ? `submodules.problem_${failed.detail}` : `error.${failed.error}`)}</p>
          {!refused && failed.detail && (
            <Disclose summary={t('common.details')}>
              <pre className={names.raw}>{failed.detail}</pre>
            </Disclose>
          )}
        </div>
      )}
    </li>
  );
}
