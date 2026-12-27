import { SquareTerminal } from 'lucide-react';
import { useState } from 'react';
import type { AgentHook } from '../../api/follow';
import type { Agent } from '../../api/types';
import { useI18n } from '../../i18n';
import { isWindows } from '../../lib/platform';
import { AGENT_NAMES } from '../../logic/agents';
import { useFollow, useHookSetup, type FollowState, type HookKind } from '../../logic/follow';
import { useKit } from '../../parts/kit';
import { Address } from '../Address';
import { Code } from '../code';
import './follow.css';

interface Props {
  kind: HookKind;
  hook: AgentHook;
  state: FollowState;
}

/** The agents on this computer, and whether they have the hook for this. */
export function HookList({ kind, label }: { kind: HookKind; label: string }) {
  const { t } = useI18n();
  const { Loading, Problem, names } = useKit();
  const state = useFollow(kind);
  const { data, error, reload } = useHookSetup();
  const [open, setOpen] = useState<Agent | null>(null);
  /** What differs between the two hooks stands in the usual place. */
  const hooks = data?.map((hook) => (kind === 'follow' ? hook : { ...hook, ...hook.hold }));
  const agents = hooks?.filter(({ installed, state }) => installed || state !== 'off') ?? [];
  const chosen = agents.find(({ agent }) => agent === open);
  return (
    <>
      {error && !data && <Problem error={error} onRetry={reload} />}
      {!data && !error && <Loading />}
      {data && agents.length === 0 && <p className={names.none}>{t('follow.none_installed')}</p>}
      {agents.length > 0 && (
        <ul className="usage-list" aria-label={label}>
          {agents.map((hook) => (
            <Row key={hook.agent} kind={kind} hook={hook} state={state} onOpen={() => setOpen(hook.agent)} />
          ))}
        </ul>
      )}
      {chosen && <HookWindow kind={kind} hook={chosen} state={state} onClose={() => setOpen(null)} />}
    </>
  );
}

function Row({ kind, hook, state, onOpen }: Props & { onOpen: () => void }) {
  const { t } = useI18n();
  const { Button, Tag, names } = useKit();
  const { agent, obstacle, version, oldest } = hook;
  const { busy, connect, openCodex } = state;
  const name = AGENT_NAMES[agent];
  const isOff = hook.state === 'off';
  const why = obstacle === 'hook_agent_too_old' ? t('follow.too_old', { oldest, version: version ?? t('follow.no_version') }) : obstacle && t(`error.${obstacle}`);
  const project = state.projects[0];
  return (
    <li>
      <span className="usage-list__text">
        <span className="usage-list__name">
          <strong>{name}</strong>
          <Tag tone={hook.state === 'on' ? 'good' : hook.state === 'outdated' ? 'warning' : undefined}>{t(`${kind}.state_${hook.state}`)}</Tag>
        </span>
        {why && <span className={names.muted}>{why}</span>}
        {hook.silenced && !isOff && <span className={names.muted}>{t(`${kind}.silenced`)}</span>}
        {agent === 'codex' && !isOff && <span className={names.muted}>{t('follow.codex_step')}</span>}
      </span>
      <span className="hook-buttons">
        {agent === 'codex' && !isOff && project && (
          <Button icon={SquareTerminal} busy={busy === 'codex'} onClick={() => void openCodex(project)}>
            {t('follow.codex_open')}
          </Button>
        )}
        {hook.state !== 'on' && !obstacle && (
          <Button label={t(isOff ? `${kind}.connect_one` : `${kind}.update_one`, { name })} onClick={onOpen}>
            {t(isOff ? 'follow.connect' : 'follow.update')}
          </Button>
        )}
        {!isOff && (
          <Button busy={busy === agent} label={t(`${kind}.disconnect_one`, { name })} onClick={() => void connect(agent, false)}>
            {t('follow.disconnect')}
          </Button>
        )}
      </span>
    </li>
  );
}

/** Before anything is written, everything that will be written. */
function HookWindow({ kind, hook, state, onClose }: Props & { onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Window } = useKit();
  const { agent, file, entries } = hook;
  const write = async () => {
    if (await state.connect(agent, true)) onClose();
  };
  return (
    <Window
      wide
      title={t(`${kind}.window`, { name: AGENT_NAMES[agent] })}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t('common.cancel')}</Button>
          <Button kind="primary" busy={state.busy === agent} onClick={() => void write()}>
            {t('follow.write')}
          </Button>
        </>
      }
    >
      <p>{t(`${kind}.means`)}</p>
      <p>{t('follow.will_write')}</p>
      <Address text={file} label={t('follow.copy_file')} />
      <div className="hook-entries" role="region" aria-label={t('follow.entries')} tabIndex={0} data-copyable>
        <Code text={entries} path="hooks.json" />
      </div>
      {agent === 'codex' && <p>{t('follow.codex_step')}</p>}
      {agent === 'codex' && kind === 'hold' && <p>{t('hold.codex_again')}</p>}
      {agent === 'codex' && kind === 'hold' && isWindows && <p>{t('hold.codex_slow')}</p>}
    </Window>
  );
}
