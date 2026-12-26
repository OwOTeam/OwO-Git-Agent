import { useI18n } from '../../i18n';
import { AGENT_NAMES } from '../../logic/agents';
import { useFollow } from '../../logic/follow';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';

/** Who tells this program what it does, and where the user wants to know. Both end here, too. */
export function FollowedList() {
  const { t } = useI18n();
  const { Button } = useKit();
  const { data, busy, connect, follow } = useFollow();
  const agents = data?.agents.filter(({ state }) => state !== 'off') ?? [];
  const projects = data?.projects ?? [];
  return (
    <>
      {agents.length > 0 && (
        <section aria-label={t('follow.list_agents')}>
          <h3 className="visits__title">{t('follow.list_agents')}</h3>
          <Gliding className="visits">
            {agents.map(({ agent }) => (
              <li key={agent}>
                <strong className="visits__text">{AGENT_NAMES[agent]}</strong>
                <Button busy={busy === agent} label={t('follow.disconnect_one', { name: AGENT_NAMES[agent] })} onClick={() => void connect(agent, false)}>
                  {t('follow.disconnect')}
                </Button>
              </li>
            ))}
          </Gliding>
        </section>
      )}
      {projects.length > 0 && (
        <section aria-label={t('follow.list_projects')}>
          <h3 className="visits__title">{t('follow.list_projects')}</h3>
          <Gliding className="visits">
            {projects.map(({ id, name }) => (
              <li key={id}>
                <strong className="visits__text">{name}</strong>
                <Button busy={busy === id} label={t('follow.stop_one', { project: name })} onClick={() => void follow(id, false)}>
                  {t('follow.stop')}
                </Button>
              </li>
            ))}
          </Gliding>
        </section>
      )}
    </>
  );
}
