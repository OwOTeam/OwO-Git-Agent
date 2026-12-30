import { Check, Clock } from 'lucide-react';
import type { AiPolicy } from '../../api/types';
import { useI18n } from '../../i18n';
import { CODEX_EXEC_FLAG, TOOL_AGENT_NAMES, useAgentTools, type useToolsQuestion } from '../../logic/agentTools';
import { useTools } from '../../logic/tools';
import { useKit } from '../../parts/kit';
import { RESULTS } from '../../parts/results';
import { Tick } from '../../parts/Tick';
import { Address } from '../Address';
import { PermissionLink } from '../PermissionLink';
import './pack.css';

/** Whether a project lets agents in at all. Most of them send what they read to a cloud. */
function Closed({ policy }: { policy: AiPolicy | undefined }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { tool, close } = useTools();
  if (!policy || policy === 'allow') return null;
  return (
    <div>
      <p className={names.muted}>{t(policy === 'local_only' ? 'pack.tools_local' : 'permissions.before')}</p>
      <PermissionLink onClose={tool?.kind === 'pack' ? close : undefined} />
    </div>
  );
}

/** In the question about the skill: the tools as well, for the agents that do not have them. */
export function ToolsQuestion({ tools, policy }: { tools: ReturnType<typeof useToolsQuestion>; policy: AiPolicy }) {
  const { t } = useI18n();
  const { Loading, Tag, names } = useKit();
  if (tools.loading) return <Loading />;
  if (!tools.rows.length) return null;
  return (
    <fieldset className="ways">
      <legend className={names.muted}>{t('pack.tools_too')}</legend>
      {tools.rows.map(({ agent, connected }) => (
        <label key={agent} className={names.check}>
          <Tick
            type="checkbox"
            checked={tools.isWanted(agent)}
            busy={tools.busy !== null}
            disabled={connected}
            onChange={() => tools.toggle(agent)}
          />
          <span className="ways__text">
            <strong>{TOOL_AGENT_NAMES[agent]}</strong>
            {connected && <Tag tone="good" icon={Check}>{t('pack.tools_connected')}</Tag>}
            {tools.hasFailed(agent) && <Tag {...RESULTS.failed}>{t('pack.tools_missing')}</Tag>}
          </span>
        </label>
      ))}
      <p className={names.muted}>{t('pack.tools_scope')}</p>
      <Closed policy={policy} />
    </fieldset>
  );
}

/** In the settings, next to the skill: the same for every project. */
export function ToolsList({ policy }: { policy: AiPolicy | undefined }) {
  const { t, number } = useI18n();
  const { Button, Disclose, Problem, Tag, names } = useKit();
  const { agents, busy, error, reload, set, waitLonger } = useAgentTools();
  if (error && !agents) return <Problem error={error} onRetry={reload} />;
  if (!agents?.length) return null;
  return (
    <section aria-label={t('pack.tools')}>
      <h3 className="pack-title">{t('pack.tools')}</h3>
      <ul className="pack-places">
        {agents.map(({ agent, connected, waits, is_hasty }) => {
          const name = TOOL_AGENT_NAMES[agent];
          return (
            <li key={agent}>
              <div className="pack-place">
                <strong>{name}</strong>
                <div className="pack-place__side">
                  <Tag tone={connected ? 'good' : 'plain'} icon={connected ? Check : undefined}>
                    {t(connected ? 'pack.tools_connected' : 'pack.tools_missing')}
                  </Tag>
                  <Tick
                    type="checkbox"
                    role="switch"
                    className="switch"
                    aria-label={t('pack.connect_label', { name })}
                    checked={connected}
                    busy={busy === agent}
                    disabled={busy !== null && busy !== agent}
                    onChange={(event) => void set(agent, event.target.checked)}
                  />
                </div>
              </div>
              {is_hasty && (
                <div className="pack-place">
                  <span className={names.muted}>
                    {/* Ten minutes are enough, but nothing in its settings promises them. */}
                    {(waits ?? 0) >= 590 ? t('pack.waits_unsure') : t('pack.waits', { number: number(waits ?? 0), count: waits ?? 0 })}
                  </span>
                  <Button icon={Clock} disabled={busy !== null} onClick={() => void waitLonger(agent)}>
                    {t('pack.wait_longer')}
                  </Button>
                </div>
              )}
              {agent === 'codex' && (
                <Disclose summary={t('pack.codex_exec_title')}>
                  <p className={`${names.muted} pack-note`}>{t('pack.codex_exec_note')}</p>
                  <Address command text={CODEX_EXEC_FLAG} label={t('pack.codex_exec_copy')} />
                </Disclose>
              )}
              {agent === 'antigravity' && (
                <p className={`${names.muted} pack-note`}>{t('pack.antigravity_tools')}</p>
              )}
            </li>
          );
        })}
      </ul>
      <p className={names.muted}>{t('pack.tools_scope')}</p>
      <Closed policy={policy} />
    </section>
  );
}
