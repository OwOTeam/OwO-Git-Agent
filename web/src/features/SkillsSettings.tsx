import { ArrowLeft, Download, Search, ShieldAlert, ShieldCheck } from 'lucide-react';
import { useId, useState } from 'react';
import { ApiError } from '../api/client';
import type { MarketSkillDetail, Skill, SkillInfo } from '../api/types';
import { useI18n } from '../i18n';
import type { SkillGroup } from '../lib/skills';
import { useSkillMarket, useSkills, type SkillsState } from '../logic/skills';
import { Gliding } from '../parts/Gliding';
import { useKit } from '../parts/kit';
import { Tick } from '../parts/Tick';
import { Code, CodeLimit } from './code';
import { PackCard } from './pack/PackCard';
import { ProjectSelect } from './ProjectSelect';

/** Installed skills with their switches, and the registry to find more. */
export function SkillsSettings() {
  const { t } = useI18n();
  const { Card, Field, Views } = useKit();
  const state = useSkills();
  const [view, setView] = useState('installed');
  return (
    <>
      <Card>
        <Field label={t('skills.place')}>
          <ProjectSelect
            projects={state.projects}
            all={t('skills.all_projects')}
            value={state.place}
            onChange={state.setPlace}
          />
        </Field>
        <Views
          label={t('skills.view')}
          value={view}
          options={[
            { id: 'installed', label: t('skills.view_installed') },
            { id: 'market', label: t('skills.view_market') },
          ]}
          onChange={setView}
        />
      </Card>
      {view === 'installed' ? (
        <>
          <PackCard
            key={state.place}
            project={state.place}
            policy={state.projects.find((project) => project.id === state.place)?.ai_policy}
            onChanged={() => void state.list.reload()}
          />
          <Installed state={state} find={() => setView('market')} />
        </>
      ) : (
        <MarketView state={state} />
      )}
    </>
  );
}

function Installed({ state, find }: { state: SkillsState; find: () => void }) {
  const { t, explain } = useI18n();
  const { Button, Card, Disclose, Empty, Loading, Problem, names } = useKit();
  const { list, groups, query } = state;
  if (list.error && !list.data) return <Problem error={list.error} onRetry={list.reload} />;
  if (!list.data) return <Loading />;
  return (
    <>
      <input
        className={names.input}
        type="search"
        value={query}
        placeholder={t('skills.filter')}
        aria-label={t('skills.filter')}
        onChange={(event) => state.setQuery(event.target.value)}
      />
      {groups.length === 0 ? (
        <Empty icon={Search} title={t(query ? 'skills.no_hits' : 'skills.empty', { query })}>
          {query ? (
            <Button kind="quiet" onClick={() => state.setQuery('')}>{t('skills.clear_filter')}</Button>
          ) : (
            <Button icon={Search} onClick={find}>{t('skills.search')}</Button>
          )}
        </Empty>
      ) : (
        <p className={names.muted}>{t(state.place ? 'skills.scope_project' : 'skills.scope_all')}</p>
      )}
      <Gliding className="skills" aria-label={t('skills.view_installed')}>
        {groups.map((group) => (
          <li key={group.main.id}>
            <Card>
              <Group group={group} state={state} />
            </Card>
          </li>
        ))}
      </Gliding>
      {list.data.problems.length > 0 && (
        <Disclose summary={t('skills.problems', { count: list.data.problems.length })}>
          <ul className={names.raw}>
            {list.data.problems.map((problem) => (
              <li key={problem.path}>
                {problem.path}: {explain(new ApiError(problem.error))}
              </li>
            ))}
          </ul>
        </Disclose>
      )}
    </>
  );
}

function Group({ group, state }: { group: SkillGroup; state: SkillsState }) {
  const { t } = useI18n();
  const { Disclose, Tag, names } = useKit();
  const { main } = group;
  const id = useId();
  // Why a switch is missing is often the same for several agents, so it is said once below them.
  const reasons = [...new Set(group.members.filter((skill) => !state.canSwitch(skill)).map(state.reason))];
  const notes = [
    ...new Set(group.members.filter((skill) => state.canSwitch(skill)).flatMap((skill) => state.note(skill) ?? [])),
  ];
  const describe = (skill: Skill) => {
    if (!state.canSwitch(skill)) return `${id}-r-${reasons.indexOf(state.reason(skill))}`;
    const note = state.note(skill);
    return note ? `${id}-n-${notes.indexOf(note)}` : undefined;
  };
  return (
    <>
      <div className="skill-head">
        <h3>{group.name}</h3>
        <Tag>{t(`skills.from_${main.place}`)}</Tag>
        <Tag>{t(main.trigger === 'agent' ? 'skills.by_agent' : `skills.trigger_${main.trigger}`)}</Tag>
      </div>
      <p className="skill-text">{main.description || t('skills.no_description')}</p>
      <p className={names.muted}>
        {t('skills.by', { author: main.author ?? main.source ?? t('skills.unknown_author') })}
      </p>
      <ul className="skill-agents" aria-label={t('skills.owners', { skill: group.name })}>
        {group.members.map((skill) => (
          <li key={skill.id}>
            <Switch skill={skill} state={state} note={describe(skill)} />
          </li>
        ))}
      </ul>
      {reasons.map((reason, at) => (
        <p key={reason} id={`${id}-r-${at}`} className={names.muted}>
          {reason}
        </p>
      ))}
      {notes.map((note, at) => (
        <p key={note} id={`${id}-n-${at}`} className={names.muted}>
          {note}
        </p>
      ))}
      <Details skill={main} state={state} />
      {main.source && main.author && (
        <Disclose summary={t('skills.source')}>
          <p className={names.mono}>{main.source}</p>
        </Disclose>
      )}
    </>
  );
}

/** `note` is the id of the text that says why the switch cannot be used or what it writes. */
function Switch({ skill, state, note }: { skill: Skill; state: SkillsState; note: string | undefined }) {
  const { t } = useI18n();
  const { names } = useKit();
  const agent = state.agentName(skill.agent);
  const mode = skill.state.mode;
  const special = mode && mode !== 'on' && mode !== 'off' ? mode : null;
  return (
    <label className={names.check}>
      <span>
        {agent}
        {special && <span className={names.muted}> · {t('skills.mode', { mode: special })}</span>}
      </span>
      <Tick
        type="checkbox"
        role="switch"
        className="switch"
        aria-label={t('skills.switch_label', { skill: skill.folder, agent })}
        aria-describedby={note}
        checked={skill.state.enabled}
        busy={state.busy !== null}
        disabled={!state.canSwitch(skill)}
        onChange={() => state.toggle(skill)}
      />
    </label>
  );
}

function Details({ skill, state }: { skill: Skill; state: SkillsState }) {
  const { t } = useI18n();
  const { Disclose, Loading, Problem, names } = useKit();
  const [loaded, setLoaded] = useState<{ text: string; files: string[] } | ApiError | null>(null);
  const load = () => {
    if (!loaded) state.loadText(skill).then(setLoaded, (error) => setLoaded(error));
  };
  return (
    <Disclose summary={t('skills.how_to_use')} onOpen={load}>
      <Usage info={skill} name={skill.folder} />
      <p className={`${names.mono} ${names.muted}`}>{skill.path}</p>
      {!loaded && <Loading />}
      {loaded instanceof Error && <Problem error={loaded} />}
      {loaded && !(loaded instanceof Error) && <Content text={loaded.text} files={loaded.files} />}
    </Disclose>
  );
}

/** Facts from the head of the file. What is not given is left out. */
function Usage({ info, name }: { info: SkillInfo; name: string }) {
  const { t } = useI18n();
  const { names } = useKit();
  const call = `/${name}${info.argument_hint ? ` ${info.argument_hint}` : ''}`;
  const facts: [string, string | null][] = [
    ['trigger', t({ automatic: 'skills.auto_use', paths: 'skills.path_use', agent: 'skills.agent_use', user: 'skills.trigger_user_text' }[info.trigger])],
    ['call', info.trigger === 'agent' ? null : call],
    ['when', info.when_to_use],
    ['paths', info.paths.join(', ')],
    ['tools', info.allowed_tools.join(', ')],
    ['version', info.version],
    ['license', info.license],
    ['needs', info.compatibility],
  ];
  return (
    <dl className="facts">
      {facts.map(
        ([key, value]) =>
          value && (
            <div key={key}>
              <dt>{t(`skills.fact_${key}`)}</dt>
              <dd className={key === 'call' || key === 'tools' || key === 'paths' ? names.mono : undefined}>{value}</dd>
            </div>
          ),
      )}
    </dl>
  );
}

function Content({ text, files }: { text: string; files: string[] }) {
  const { t } = useI18n();
  const { names } = useKit();
  return (
    <>
      <p>
        <strong>{t('skills.files', { count: files.length })}</strong>
      </p>
      <ul className={names.raw}>
        {files.map((file) => (
          <li key={file}>{file}</li>
        ))}
      </ul>
      <p>
        <strong>{t('skills.directions')}</strong>
      </p>
      <CodeLimit text={text} path="SKILL.md" />
      <pre className={names.raw} tabIndex={0}>
        <Code text={text} path="SKILL.md" />
      </pre>
    </>
  );
}

function MarketView({ state }: { state: SkillsState }) {
  const { t, language } = useI18n();
  const { Button, Card, Empty, Loading, Problem, names } = useKit();
  const market = useSkillMarket();
  const { found, detail } = market;
  if (market.chosen) {
    return (
      <>
        <div className={names.row}>
          <Button kind="quiet" icon={ArrowLeft} onClick={() => market.choose(null)}>
            {t('skills.back')}
          </Button>
        </div>
        {detail.error && <Problem error={detail.error} onRetry={detail.reload} />}
        {detail.loading && <Loading />}
        {detail.data && <MarketDetail key={detail.data.id} skill={detail.data} state={state} />}
      </>
    );
  }
  const number = new Intl.NumberFormat(language, { notation: 'compact' });
  return (
    <>
      <input
        className={names.input}
        type="search"
        value={market.typed}
        placeholder={t('skills.search')}
        aria-label={t('skills.search')}
        onChange={(event) => market.setTyped(event.target.value)}
      />
      <p className={names.muted}>{t('skills.search_hint')}</p>
      {found.error && <Problem error={found.error} onRetry={found.reload} />}
      {found.loading && <Loading />}
      {found.data?.length === 0 && (
        <Empty icon={Search} title={t('skills.no_hits', { query: market.typed })}>
          <Button kind="quiet" onClick={() => market.setTyped('')}>{t('common.clear_search')}</Button>
        </Empty>
      )}
      <ul className="skills" aria-label={t('skills.view_market')} hidden={!found.data?.length}>
        {(found.data ?? []).map((skill) => (
          <li key={skill.id}>
            <Card>
              <div className="skill-head">
                <h3>{skill.name}</h3>
                <Button kind="quiet" label={t('skills.show_label', { skill: skill.name })} onClick={() => market.choose(skill.id)}>
                  {t('skills.show')}
                </Button>
              </div>
              <p className={names.muted}>
                {t('skills.by', { author: skill.source })} ·{' '}
                {t('skills.installs', { number: number.format(skill.installs) })}
              </p>
            </Card>
          </li>
        ))}
      </ul>
    </>
  );
}

/** Everything is shown before anything is copied: a skill steers an agent. */
function MarketDetail({ skill, state }: { skill: MarketSkillDetail; state: SkillsState }) {
  const { t } = useI18n();
  const { Button, Card, Note, Tag, names } = useKit();
  const [agents, setAgents] = useState<string[]>([]);
  const toggle = (id: string) =>
    setAgents(agents.includes(id) ? agents.filter((other) => other !== id) : [...agents, id]);
  return (
    <>
      <Card title={skill.name}>
        <p className="skill-text">{skill.description || t('skills.no_description')}</p>
        <p className={names.muted}>
          {t('skills.by', { author: skill.author ?? skill.source })} ·{' '}
          <span className={names.mono}>{skill.source}</span>
        </p>
        <Usage info={skill} name={skill.name} />
      </Card>
      <Card title={t('skills.audits')}>
        {skill.audits.length === 0 && <p className={names.muted}>{t('skills.no_audits')}</p>}
        <ul className="audits">
          {skill.audits.map((audit) => (
            <li key={audit.scanner}>
              <Tag tone={audit.passed ? 'plain' : 'warning'} icon={audit.passed ? ShieldCheck : ShieldAlert}>
                {t(audit.passed ? 'skills.audit_passed' : 'skills.audit_failed')}
              </Tag>
              <span>
                <strong>{audit.scanner}</strong> <span className={names.muted}>{audit.summary}</span>
              </span>
            </li>
          ))}
        </ul>
        <Content text={skill.text} files={skill.files} />
      </Card>
      <Card title={t('skills.install')}>
        <Note>{t('skills.trust')}</Note>
        <fieldset className={names.stack}>
          <legend>{t('skills.choose_agents')}</legend>
          <div className="skill-agents">
            {state.agents.map((agent) => (
              <label key={agent.id} className={names.check}>
                <input type="checkbox" checked={agents.includes(agent.id)} onChange={() => toggle(agent.id)} />
                {agent.name}
              </label>
            ))}
          </div>
          {state.agents.length === 0 && <p className={names.muted}>{t('skills.missing_agents')}</p>}
        </fieldset>
        <div className={names.row}>
          <Button
            kind="primary"
            icon={Download}
            busy={state.busy === 'install'}
            disabled={agents.length === 0}
            onClick={() => void state.install(skill, agents)}
          >
            {t('skills.install_pack')}
          </Button>
        </div>
      </Card>
    </>
  );
}
