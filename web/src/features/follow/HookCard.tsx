import { SquareTerminal } from 'lucide-react';
import { useState } from 'react';
import type { AgentHook } from '../../api/follow';
import type { Agent } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENT_NAMES } from '../../logic/agents';
import { useFollow, useHookSetup, type FollowState } from '../../logic/follow';
import { useKit } from '../../parts/kit';
import { Address } from '../Address';
import { Code } from '../code';
import './follow.css';

/** In the settings: which agents outside of this program tell it what they do. */
export function HookCard() {
  const { t } = useI18n();
  const { Card, Loading, Problem, names } = useKit();
  const state = useFollow();
  const { data, error, reload } = useHookSetup();
  const [open, setOpen] = useState<Agent | null>(null);
  const agents = data?.filter(({ installed, state }) => installed || state !== 'off') ?? [];
  const chosen = agents.find(({ agent }) => agent === open);
  return (
    <Card title={t('follow.title')}>
      <p>{t('follow.text')}</p>
      <p className={names.muted}>{t('follow.each_project')}</p>
      {error && !data && <Problem error={error} onRetry={reload} />}
      {!data && !error && <Loading />}
      {data && agents.length === 0 && <p className={names.none}>{t('follow.none_installed')}</p>}
      {agents.length > 0 && (
        <ul className="usage-list" aria-label={t('follow.title')}>
          {agents.map((hook) => (
            <Row key={hook.agent} hook={hook} state={state} onOpen={() => setOpen(hook.agent)} />
          ))}
        </ul>
      )}
      {chosen && <HookWindow hook={chosen} state={state} onClose={() => setOpen(null)} />}
    </Card>
  );
}

function Row({ hook, state, onOpen }: { hook: AgentHook; state: FollowState; onOpen: () => void }) {
  const { t } = useI18n();
  const { Button, Tag, names } = useKit();
  const { agent, obstacle, version, oldest } = hook;
  const { busy, connect, data, openCodex } = state;
  const name = AGENT_NAMES[agent];
  const isOff = hook.state === 'off';
  const why = obstacle === 'hook_agent_too_old' ? t('follow.too_old', { oldest, version: version ?? t('follow.no_version') }) : obstacle && t(`error.${obstacle}`);
  const project = data?.projects[0];
  return (
    <li>
      <span className="usage-list__text">
        <span className="usage-list__name">
          <strong>{name}</strong>
          <Tag tone={hook.state === 'on' ? 'good' : hook.state === 'outdated' ? 'warning' : undefined}>{t(`follow.state_${hook.state}`)}</Tag>
        </span>
        {why && <span className={names.muted}>{why}</span>}
        {hook.silenced && !isOff && <span className={names.muted}>{t('follow.silenced')}</span>}
        {agent === 'codex' && !isOff && <span className={names.muted}>{t('follow.codex_step')}</span>}
      </span>
      <span className="hook-buttons">
        {agent === 'codex' && !isOff && project && (
          <Button icon={SquareTerminal} busy={busy === 'codex'} onClick={() => void openCodex(project)}>
            {t('follow.codex_open')}
          </Button>
        )}
        {hook.state !== 'on' && !obstacle && (
          <Button label={t(isOff ? 'follow.connect_one' : 'follow.update_one', { name })} onClick={onOpen}>
            {t(isOff ? 'follow.connect' : 'follow.update')}
          </Button>
        )}
        {!isOff && (
          <Button busy={busy === agent} label={t('follow.disconnect_one', { name })} onClick={() => void connect(agent, false)}>
            {t('follow.disconnect')}
          </Button>
        )}
      </span>
    </li>
  );
}

/** Before anything is written, everything that will be written. */
function HookWindow({ hook, state, onClose }: { hook: AgentHook; state: FollowState; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Window } = useKit();
  const { agent, file, entries } = hook;
  const write = async () => {
    if (await state.connect(agent, true)) onClose();
  };
  return (
    <Window
      wide
      title={t('follow.window', { name: AGENT_NAMES[agent] })}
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
      <p>{t('follow.means')}</p>
      <p>{t('follow.will_write')}</p>
      <Address text={file} label={t('follow.copy_file')} />
      <div className="hook-entries" role="region" aria-label={t('follow.entries')} tabIndex={0} data-copyable>
        <Code text={entries} path="hooks.json" />
      </div>
      {agent === 'codex' && <p>{t('follow.codex_step')}</p>}
    </Window>
  );
}
