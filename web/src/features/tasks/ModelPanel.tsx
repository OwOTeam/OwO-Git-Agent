import { Layers, RotateCcw, Save, Search, Terminal, type LucideIcon } from 'lucide-react';
import { useEffect, useId, useState } from 'react';
import type { AgentModel } from '../../api/agentModels';
import type { Agent, Project, TaskRoute, TaskSource } from '../../api/types';
import { useI18n } from '../../i18n';
import { lacksName } from '../../lib/agentModels';
import { useProjectModel } from '../../logic/agentModels';
import { AGENT_NAMES } from '../../logic/agents';
import { FOLLOW, OWN, TYPED, useModelChoice, type ModelChoice, type Next } from '../../logic/modelChoice';
import { usePlans } from '../../logic/plans';
import { useShell } from '../../logic/shell';
import { type ListedSource, type TaskCatalog, type resultFor } from '../../logic/taskModels';
import { Dropped, Option } from '../../parts/Dropped';
import { useKit } from '../../parts/kit';
import { PermissionLink } from '../PermissionLink';
import { ProviderModels, SourceFacts } from './ProviderModels';

interface RoutedChoices {
  catalog: TaskCatalog;
  selected: TaskRoute | null;
  choose: (route: TaskRoute) => void;
  only?: boolean;
  trial?: ReturnType<typeof resultFor>;
}

interface Props {
  project: Project;
  agent: Agent;
  value: AgentModel | null;
  /** What counts for an agent without a choice of its own. */
  nextOf: (agent: Agent) => Next;
  /** Both agents can be chosen. A task that has begun stays with its own. */
  onAgent?: (agent: Agent) => void;
  onChange: (value: AgentModel | null) => void;
  routed?: RoutedChoices;
  disabled?: boolean;
  label?: string;
}

interface Source {
  id: Agent;
  name: string;
  icon: LucideIcon;
  /** Who does the work with a model from here. */
  agent: Agent;
}

/** Where models come from, in the order of the panel. The panel is drawn from this list alone. */
const SOURCES: Source[] = [
  { id: 'claude', name: AGENT_NAMES.claude, icon: Terminal, agent: 'claude' },
  { id: 'codex', name: AGENT_NAMES.codex, icon: Terminal, agent: 'codex' },
];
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
  const { agent, project, value, nextOf, onAgent, routed } = props;
  // The lists come from the agents, which are not started for somebody who only looks at a task.
  // Both are kept here: choosing the other agent must neither ask again nor empty its list.
  const [opened, setOpened] = useState(false);
  const asks = (id: Agent) => !routed?.only && (id === agent ? opened || !!onAgent : opened && !!onAgent);
  const choices = {
    claude: useModelChoice('claude', project, agent === 'claude' ? value : null, nextOf('claude'), asks('claude')),
    codex: useModelChoice('codex', project, agent === 'codex' ? value : null, nextOf('codex'), asks('codex')),
  };
  const both = !!(onAgent || routed);
  const [source, setSource] = useState(routed?.only ? routed.selected?.provider ?? 'all' : 'all');
  const providers = routed?.catalog.sources ?? [];
  const providerId = providers.find((one) => one.id === source && one.available)?.id;
  const expand = routed?.catalog.expand;
  useEffect(() => {
    if (opened && providerId) expand?.(providerId);
  }, [opened, providerId, expand]);
  const selected = routed?.selected;
  const provider = providers.find((one) => one.id === selected?.provider);
  const { title, level } = selected
    ? { title: `${selected.model} · ${provider?.name ?? selected.provider}`, level: null }
    : choices[agent];
  return (
    <Dropped
      icon={provider?.icon ?? Terminal}
      side="end"
      label={props.label ?? t(onAgent ? 'task.who' : 'model.model')}
      disabled={props.disabled}
      hot={!selected && lacksName(value)}
      onOpen={() => {
        setOpened(true);
        routed?.catalog.reopen(providerId);
      }}
      value={<><span>{title}</span>{level && <small>{level}</small>}</>}
      spoken={selected ? title : [AGENT_NAMES[agent], title !== AGENT_NAMES[agent] && title, level].filter(Boolean).join(' · ')}
      className={both ? 'model-panel model-panel--both' : 'model-panel'}
    >
      {(close) => <Choices {...props} choices={choices} source={source} setSource={setSource} providers={providers} close={close} />}
    </Dropped>
  );
}

interface ListPanel extends Props {
  choices: Record<Agent, ModelChoice>;
  source: string;
  setSource: (id: string) => void;
  providers: ListedSource[];
  close: () => void;
}

function Choices({ project, agent, value, onAgent, onChange, choices, source, setSource, providers, routed, close }: ListPanel) {
  const { t } = useI18n();
  const { Button, Field, Loading, Problem, Views, names } = useKit();
  const { openSettings } = useShell();
  const choice = choices[agent];
  const [query, setQuery] = useState('');
  const find = query.trim().toLowerCase();
  const [typing, setTyping] = useState(value !== null && choice.strange !== null);
  const kept = useProjectModel(project, agent);
  const railId = useId();
  const plans = usePlans().data;
  const both = !!(onAgent || routed);
  const subscriptions = routed?.only ? [] : SOURCES;
  const shown = subscriptions.filter((one) => (both ? source === 'all' || source === one.id : one.agent === agent));
  const matches = (one: TaskSource) => !find || one.id === source ||
    one.name.toLowerCase().includes(find) || one.models.some(({ model }) => model.toLowerCase().includes(find));
  const matching = providers.filter(matches);
  const providerLists = matching.filter((one) => one.id === source || source === 'all');
  const settings = () => {
    close();
    openSettings('models');
  };
  const configured = providers.some((one) => one.models.length > 0 && one.reason !== 'ai_key_missing') ||
    providers.some((one) => one.id === 'custom' && one.available);
  const showSubscription = !routed?.selected && (!both || source === 'all' || source === agent);
  const { now, efforts, usual, means } = choice;
  const hints = [onAgent && value && t('model.from_task'), means && t('model.means', { model: means })].filter(Boolean);
  const levels = [...efforts, ...(now.effort && !efforts.includes(now.effort) ? [now.effort] : [])];
  return (
    <>
      {both && (
        <label className="model-panel__find">
          <Search size={16} aria-hidden />
          <input type="search" data-focus value={query} aria-label={t('model.find')} placeholder={t('model.find')}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
                event.preventDefault();
                event.stopPropagation();
              }
            }} />
        </label>
      )}
      <div className="model-panel__body">
        {both && (
          <div className="model-panel__rail" role="group" aria-label={t('task.sources')} data-quiet-bars>
            <button type="button" aria-pressed={source === 'all'} onClick={() => setSource('all')}><Layers size={16} aria-hidden /><span>{t('model.all')}</span></button>
            {subscriptions.map(({ id, name, icon: Picture }) => {
              const gateway = plans?.find((plan) => plan.agent === id)?.gateway;
              const details = gateway ? t('task.payer_agent_gateway') : `${t('models.cloud')} · ${t('task.payer_subscription')}`;
              return (
                <button key={id} type="button" aria-label={name} aria-describedby={`${railId}-${id}`}
                  aria-pressed={source === id} onClick={() => setSource(id)}>
                  <Picture size={16} aria-hidden />
                  <span><span className="model-panel__source-name" title={name}>{name}</span><small id={`${railId}-${id}`} title={details}>{details}</small></span>
                </button>
              );
            })}
            {matching.map((one) => (
              <button key={one.id} type="button" aria-label={one.name} aria-describedby={`${railId}-${one.id}`}
                aria-pressed={source === one.id} onClick={() => setSource(one.id)}>
                <one.icon size={16} aria-hidden />
                <span><span className="model-panel__source-name" title={one.name}>{one.name}</span><SourceFacts source={one} id={`${railId}-${one.id}`} /></span>
              </button>
            ))}
          </div>
        )}
        <div className="model-panel__list">
          {routed?.catalog.data && !configured && !find && (
            <div className="panel__part">
              <p className={names.muted}>{t('task.no_providers')}</p>
              <Button onClick={settings}>{t('settings.models')}</Button>
            </div>
          )}
          {shown.map((one) => (
            <Models
              key={one.id}
              source={one}
              choice={choices[one.id]}
              isAgent={!routed?.selected && one.id === agent && !typing}
              query={find}
              onChoose={(model, types) => {
                setTyping(types);
                onAgent?.(one.agent);
                onChange(model);
              }}
            />
          ))}
          {routed && providerLists.map((one) => (
            <ProviderModels key={one.id} source={one} query={find} expanded={source === one.id}
              selected={routed.selected} trial={routed.trial}
              onChoose={(model) => routed.choose({ provider: one.id, model })} />
          ))}
          {routed?.catalog.loading && <Loading label={t('model.loading')} />}
          {routed?.catalog.error && <Problem error={routed.catalog.error} onRetry={routed.catalog.reload} />}

        </div>
      </div>
      {showSubscription && typing && value && (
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
      {showSubscription && hints.length > 0 && <p className={`${names.muted} model-panel__note`}>{hints.join(' · ')}</p>}
      {showSubscription && <div className="model-panel__foot">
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
      </div>}
    </>
  );
}

interface ListProps {
  source: Source;
  choice: ModelChoice;
  /** This agent does the work, and with a model from the list. */
  isAgent: boolean;
  query: string;
  onChoose: (value: AgentModel | null, types: boolean) => void;
}

function Models({ source: { agent, name }, choice, isAgent, query, onChoose }: ListProps) {
  const { t } = useI18n();
  const { Loading, names } = useKit();
  const left = useWeekLeft()(agent);
  const { offers, listed, follows, strange, canLeave, chosen, pick, followText, ownText, error, loading, allowed } = choice;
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
