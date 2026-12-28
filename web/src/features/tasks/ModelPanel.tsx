import { Layers, RotateCcw, Save, Search, Terminal } from 'lucide-react';
import { useState } from 'react';
import type { AgentModel } from '../../api/agentModels';
import type { Agent, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { lacksName } from '../../lib/agentModels';
import { useProjectModel } from '../../logic/agentModels';
import { AGENT_NAMES } from '../../logic/agents';
import { FOLLOW, OWN, TYPED, useModelChoice, type ModelChoice, type Next } from '../../logic/modelChoice';
import { usePlans } from '../../logic/plans';
import { Dropped, Option } from '../../parts/Dropped';
import { useKit } from '../../parts/kit';
import { PermissionLink } from '../PermissionLink';

interface Props {
  project: Project;
  agent: Agent;
  value: AgentModel | null;
  /** What counts for an agent without a choice of its own. */
  nextOf: (agent: Agent) => Next;
  /** Both agents can be chosen. A task that has begun stays with its own. */
  onAgent?: (agent: Agent) => void;
  onChange: (value: AgentModel | null) => void;
}

const AGENTS: Agent[] = ['claude', 'codex'];
const WEEK = 7 * 24 * 60;

/** What is left of the week, as far as somebody knows it. */
export function useWeekLeft() {
  const { t } = useI18n();
  const plans = usePlans();
  return (agent: Agent) => {
    const week = plans.data?.find((plan) => plan.agent === agent)?.windows.find(({ minutes, scope }) => minutes === WEEK && !scope);
    return week && t('task.week_left', { percent: Math.round(week.left) });
  };
}

/** The button with the model, and the panel with all of them. */
export function ModelPanel(props: Props) {
  const { t } = useI18n();
  const { agent, project, value, nextOf, onAgent } = props;
  // The lists come from the agents, which are not started for somebody who only looks at a task.
  // Both are kept here: choosing the other agent must neither ask again nor empty its list.
  const [opened, setOpened] = useState(false);
  const asks = (id: Agent) => (id === agent ? opened || !!onAgent : opened && !!onAgent);
  const choices = {
    claude: useModelChoice('claude', project, agent === 'claude' ? value : null, nextOf('claude'), asks('claude')),
    codex: useModelChoice('codex', project, agent === 'codex' ? value : null, nextOf('codex'), asks('codex')),
  };
  const { title, level } = choices[agent];
  return (
    <Dropped
      icon={Terminal}
      side="end"
      label={t(onAgent ? 'task.who' : 'model.model')}
      hot={lacksName(value)}
      onOpen={() => setOpened(true)}
      value={<><span>{title}</span>{level && <small>{level}</small>}</>}
      spoken={[AGENT_NAMES[agent], title !== AGENT_NAMES[agent] && title, level].filter(Boolean).join(' · ')}
      className={onAgent ? 'model-panel model-panel--both' : 'model-panel'}
    >
      {() => <Choices {...props} choices={choices} />}
    </Dropped>
  );
}

function Choices({ project, agent, value, onAgent, onChange, choices }: Props & { choices: Record<Agent, ModelChoice> }) {
  const { t } = useI18n();
  const { Button, Field, Views, names } = useKit();
  const choice = choices[agent];
  const [source, setSource] = useState<Agent | 'all'>('all');
  const [query, setQuery] = useState('');
  const [typing, setTyping] = useState(value !== null && choice.strange !== null);
  const kept = useProjectModel(project, agent);
  const shown = !onAgent ? [agent] : source === 'all' ? AGENTS : [source];
  const choose = (of: Agent, model: AgentModel | null) => {
    if (of !== agent) onAgent?.(of);
    onChange(model);
  };
  const { now, efforts, usual, means } = choice;
  const hints = [onAgent && value && t('model.from_task'), means && t('model.means', { model: means })].filter(Boolean);
  const levels = [...efforts, ...(now.effort && !efforts.includes(now.effort) ? [now.effort] : [])];
  return (
    <>
      {onAgent && (
        <label className="model-panel__find">
          <Search size={16} aria-hidden />
          <input type="search" value={query} aria-label={t('model.find')} placeholder={t('model.find')} onChange={(event) => setQuery(event.target.value)} />
        </label>
      )}
      <div className="model-panel__body">
        {onAgent && (
          <div className="model-panel__rail" role="group" aria-label={t('task.agent')}>
            <button type="button" aria-pressed={source === 'all'} onClick={() => setSource('all')}><Layers size={16} aria-hidden /><span>{t('model.all')}</span></button>
            {AGENTS.map((id) => (
              <button key={id} type="button" aria-pressed={source === id} onClick={() => setSource(id)}><Terminal size={16} aria-hidden /><span>{AGENT_NAMES[id]}</span></button>
            ))}
          </div>
        )}
        <div className="model-panel__list">
          {shown.map((id) => (
            <Models
              key={id}
              agent={id}
              choice={choices[id]}
              isAgent={id === agent && !typing}
              query={query.trim().toLowerCase()}
              onChoose={(model, types) => {
                setTyping(types);
                choose(id, model);
              }}
            />
          ))}
        </div>
      </div>
      {typing && value && (
        <div className="panel__part">
          <Field label={t('model.name')} hint={lacksName(value) ? t('model.name_missing') : AGENT_NAMES[agent]}>
            <input
              className={names.input}
              autoFocus
              aria-invalid={lacksName(value) || undefined}
              value={value.model ?? ''}
              placeholder={agent === 'claude' ? 'claude-opus-5-6' : 'gpt-6.2-sol'}
              spellCheck={false}
              autoCapitalize="none"
              onChange={(event) => onChange({ model: event.target.value.trim(), effort: value.effort })}
            />
          </Field>
        </div>
      )}
      {hints.length > 0 && <p className={`${names.muted} model-panel__note`}>{hints.join(' · ')}</p>}
      <div className="model-panel__foot">
        {levels.length ? (
          <Views
            label={t('model.effort')}
            value={now.effort ?? ''}
            options={[{ id: '', label: usual ? t('model.usual_effort', { effort: usual }) : t('model.own_short') }, ...levels.map((id) => ({ id, label: id }))]}
            onChange={(id) => onChange({ model: now.model, effort: id || null })}
          />
        ) : (
          <p className={names.muted}>{t('model.no_effort')}</p>
        )}
        {onAgent && value && (
          <Button icon={Save} busy={kept.busy} disabled={lacksName(value)} onClick={() => void kept.save(value).then(() => onChange(null))}>
            {t('model.keep')}
          </Button>
        )}
        {onAgent && !value && kept.own && (
          <Button icon={RotateCcw} busy={kept.busy} onClick={() => void kept.save(null)}>{t('model.forget')}</Button>
        )}
      </div>
    </>
  );
}

interface ListProps {
  agent: Agent;
  choice: ModelChoice;
  /** This agent does the work, and with a model from the list. */
  isAgent: boolean;
  query: string;
  onChoose: (value: AgentModel | null, types: boolean) => void;
}

function Models({ agent, choice, isAgent, query, onChoose }: ListProps) {
  const { t } = useI18n();
  const { Loading, names } = useKit();
  const left = useWeekLeft()(agent);
  const { offers, listed, follows, strange, canLeave, chosen, pick, followText, ownText, error, loading, allowed } = choice;
  const name = AGENT_NAMES[agent];
  const rows = [
    ...(follows ? [{ id: FOLLOW, title: followText! }] : []),
    ...(canLeave ? [{ id: OWN, title: ownText }] : []),
    ...listed.map((offer) => ({ id: offer.model, title: offer.name })),
    ...(strange ? [{ id: strange, title: strange }] : []),
    { id: TYPED, title: t('model.type') },
  ].filter(({ title }) => !query || `${title} ${name}`.toLowerCase().includes(query));
  if (!rows.length) return null;
  return (
    <section role="group" aria-label={t('model.offers', { agent: name })}>
      <h3>{name}{left && <small>{left}</small>}</h3>
      {rows.map(({ id, title }) => (
        <Option key={id} title={title} chosen={isAgent && chosen === id} onChoose={() => onChoose(pick(id), id === TYPED)} />
      ))}
      {loading && !listed.length && <Loading label={t('model.loading')} />}
      {!allowed && <div className="panel__part"><p className={names.muted}>{t('model.list_later', { agent: name })}</p><PermissionLink /></div>}
      {(error || offers?.error) && <p className={`${names.muted} model-panel__note`}>{t('model.no_offers', { agent: name })}</p>}
    </section>
  );
}
