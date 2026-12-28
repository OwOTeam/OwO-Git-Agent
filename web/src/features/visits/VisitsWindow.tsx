import { Bot, CircleCheck, EyeOff, Plus, Settings, Unplug } from 'lucide-react';
import { useMemo, useState } from 'react';
import type { RequestEnding } from '../../api/requests';
import type { Project } from '../../api/types';
import type { Visit } from '../../api/visits';
import { useI18n } from '../../i18n';
import { useFolds } from '../../lib/folds';
import { needsPermission } from '../../lib/permissions';
import { visitGroups, type VisitGroup } from '../../lib/visitGroups';
import { AGENT_NAMES } from '../../logic/agents';
import { useClock } from '../../logic/conversations';
import { useFollow } from '../../logic/follow';
import { useShell } from '../../logic/shell';
import { useAddElsewhere, useVisits, useVisitWords } from '../../logic/visits';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import { RESULTS, STEPS, type Look } from '../../parts/results';
import { Tick } from '../../parts/Tick';
import { Details } from '../../parts/Unfold';
import { PermissionLink } from '../PermissionLink';
import { HeldProjects } from '../holding/HeldProjects';
import { AsksHistory } from './AsksHistory';
import './visits.css';

/** Which agents outside of this program used it, and for what. */
export function VisitsWindow({ onClose, projects, showAsks }: { onClose: () => void; projects: Project[]; showAsks?: boolean }) {
  const { t } = useI18n();
  const { Window, Views } = useKit();
  const [view, setView] = useState(showAsks ? 'asks' : 'recent');
  return (
    <Window wide title={t('visits.title')} onClose={onClose}>
      <div className="visits__views">
        <Views label={t('visits.title')} value={view} onChange={setView} options={[
          { id: 'recent', label: t('visits.recent') },
          { id: 'asks', label: t('talk_asks.history') },
        ]} />
      </div>
      <div className="visits__scroll" key={view}>
        {view === 'asks' ? <AsksHistory projects={projects} /> : <VisitActivity onClose={onClose} />}
      </div>
    </Window>
  );
}

function VisitActivity({ onClose }: { onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Empty, Loading, Problem, names } = useKit();
  const { openSettings } = useShell();
  const { data, error, reload } = useVisits();
  return (
    <>
      {error && !data && <Problem error={error} onRetry={reload} />}
      {!data && !error && <Loading />}
      {data && (
        <>
          {data.visits.length ? (
            <Recent visits={data.visits} onClose={onClose} />
          ) : (
            <Empty icon={Bot} title={t('visits.none')}>
              <Button icon={Settings} onClick={() => { onClose(); openSettings('models'); }}>
                {t('servers.open_services')}
              </Button>
            </Empty>
          )}
          <Connections />
          <PauseSwitch />
          <StoppedAgents />
          <HeldProjects />
          <p className={names.muted}>{t('visits.recent_scope')}</p>
        </>
      )}
    </>
  );
}

const PAGE = 10;

function Recent({ visits, onClose }: { visits: Visit[]; onClose: () => void }) {
  const { t } = useI18n();
  useClock(true);
  return (
    <Gliding className="visits__groups" aria-label={t('visits.recent')}>
      {visitGroups(visits).map((group) => (
        <li key={group.key}>
          <Activity group={group} onClose={onClose} />
        </li>
      ))}
    </Gliding>
  );
}

function Activity({ group, onClose }: { group: VisitGroup; onClose: () => void }) {
  const { t, ago, dateTime } = useI18n();
  const { Button, Tag, names } = useKit();
  const { name, did } = useVisitWords();
  const [limit, setLimit] = useState(PAGE);
  const { active, last, steps, today, minimum } = group;
  const action = did(last);
  return (
    <Details className="visits__fold" onToggle={(open) => { if (!open) setLimit(PAGE); }}>
      <summary>
        <strong className="visits__name" title={name(last)}><bdi>{name(last)}</bdi></strong>
        <span className="visits__what" title={action}>{action}</span>
        <span className={`visits__when ${names.muted}`}>
          <time dateTime={last.last} title={dateTime(last.last)}>{ago(last.last)}</time>
          <span>{t(minimum ? 'visits.minimum' : 'visits.today', { count: today })}</span>
        </span>
        {active && <Tag tone="active" icon={Bot}>{t('visits.now')}</Tag>}
      </summary>
      <Gliding className="visits">
        {steps.slice(0, limit).map((visit) => <Line key={visit.id} visit={visit} onClose={onClose} />)}
      </Gliding>
      {steps.length > limit && (
        <div className={names.row}>
          <Button kind="quiet" onClick={() => setLimit(limit + PAGE)}>{t('history.more')}</Button>
        </div>
      )}
    </Details>
  );
}

/** Remember only the two switches. No visitor name, connection or folder is saved. */
function Connections() {
  const { t } = useI18n();
  const { Button, Problem } = useKit();
  const { folds, change } = useFolds('owo-visits-folds');
  const { busy, connect, follow, agents, projects, error, reload } = useFollow();
  const connected = agents.filter(({ state }) => state !== 'off');
  if (error) return <Problem error={error} onRetry={reload} />;
  const lists = [
    {
      key: 'agents', label: t('follow.list_agents'), title: t('visits.connected', { count: connected.length }),
      items: connected.map(({ agent }) => ({
        id: agent, name: AGENT_NAMES[agent], icon: Unplug,
        action: t('follow.disconnect'), label: t('follow.disconnect_one', { name: AGENT_NAMES[agent] }),
        run: () => void connect(agent, false),
      })),
    },
    {
      key: 'projects', label: t('follow.list_projects'), title: t('visits.following', { count: projects.length }),
      items: projects.map(({ id, name }) => ({
        id, name, icon: EyeOff,
        action: t('follow.stop'), label: t('follow.stop_one', { project: name }),
        run: () => void follow(id, false),
      })),
    },
  ];
  return lists.filter(({ items }) => items.length).map(({ key, label, title, items }) => (
    <section key={key} aria-label={label}>
      <Details className="visits__fold" open={folds[key] ?? false} onToggle={(open) => change({ [key]: open })}>
        <summary>
          <strong>{title}</strong>
          <span className="visits__what">{items.map(({ name }) => name).join(' · ')}</span>
        </summary>
        <Gliding className="visits visits__connections">
          {items.map(({ id, name, icon, action, label, run }) => (
            <li key={id}>
              <strong className="visits__name" title={name} data-copyable>{name}</strong>
              <Button icon={icon} busy={busy === id} label={label} onClick={run}>{action}</Button>
            </li>
          ))}
        </Gliding>
      </Details>
    </section>
  ));
}

/** Stops all of them at once. The service refuses, not this window. */
export function PauseSwitch() {
  const { t } = useI18n();
  const { Choice } = useKit();
  const { data, busy, change } = useVisits();
  const paused = data?.paused ?? false;
  return (
    <Choice label={t('visits.pause')} hint={t(paused ? 'visits.paused_hint' : 'visits.pause_effect')}>
      <Tick
        type="checkbox"
        role="switch"
        className="switch"
        aria-label={t('visits.pause')}
        checked={paused}
        busy={busy}
        disabled={!data}
        onChange={(event) => void change({ paused: event.target.checked })}
      />
    </Choice>
  );
}

/** Those that may not ask for Git commands any more, until the user takes it back here. */
function StoppedAgents() {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const { data, busy, allow } = useVisits();
  if (!data?.stopped.length) return null;
  return (
    <section aria-label={t('visits.stopped')}>
      <h3 className="visits__title">{t('visits.stopped')}</h3>
      <ul className="visits">
        {data.stopped.map((stopped) => {
          const name = stopped.name ?? t('visits.nameless');
          return (
            <li key={`${stopped.project}:${stopped.name}`}>
              <span className="visits__text">
                <strong>{name}</strong>
                <span className={names.muted}>{t('visits.stopped_in', { project: stopped.project_name })}</span>
              </span>
              <Button
                icon={CircleCheck}
                disabled={busy}
                label={t('visits.allow_label', { name, project: stopped.project_name })}
                onClick={() => void allow(stopped)}
              >
                {t('visits.allow')}
              </Button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

/** How a request ended, in the colours of all other results. */
const ENDINGS: Record<RequestEnding, Look> = {
  waiting: RESULTS.approval,
  done: RESULTS.passed,
  failed: RESULTS.failed,
  refused: RESULTS.cancelled,
  expired: RESULTS.cancelled,
  withdrawn: RESULTS.cancelled,
  not_possible: RESULTS.cancelled,
  allowed: RESULTS.passed,
  unsaved: STEPS.failed,
};

/** Only for a folder in a repository. */
function AddButton({ folder }: { folder: string }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { busy, add } = useAddElsewhere();
  return (
    <span className="visits__act">
      <Button icon={Plus} busy={busy} label={t('visits.add_label', { folder })} onClick={() => void add(folder)}>
        {t('visits.add')}
      </Button>
    </span>
  );
}

function Line({ visit, onClose }: { visit: Visit; onClose: () => void }) {
  const { t, language, dateTime, number } = useI18n();
  const { Tag, names } = useKit();
  const { did, why } = useVisitWords();
  const { count, failed, first, last, elsewhere } = visit;
  const clock = useMemo(() =>
    new Intl.DateTimeFormat(language, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }), [language]);
  const today = new Date().toDateString();
  const when = (time: string) => new Date(time).toDateString() === today ? clock.format(new Date(time)) : dateTime(time);
  const times = count > 1 && t('visits.times', { count: number(count) });
  const reasons = [why(visit), visit.why];
  const more = elsewhere ? [did(visit), times] : [did(visit), times, ...reasons];
  return (
    <li>
      <span className="visits__text">
        <span>{more.filter(Boolean).join(' · ')}</span>
        {elsewhere && (
          <>
            <span className={`${names.mono} visits__folder`}>{elsewhere.folder}</span>
            <span className={names.muted}>{reasons.filter(Boolean).join(' · ')}</span>
          </>
        )}
        {elsewhere?.place === 'not_listed' && <AddButton folder={elsewhere.folder} />}
        {needsPermission(visit.refused) && (
          <span className="visits__act"><PermissionLink onClose={onClose} /></span>
        )}
      </span>
      <span className="visits__side">
        {visit.ended ? (
          <Tag {...ENDINGS[visit.ended]}>{t(`visits.ended_${visit.ended}`)}</Tag>
        ) : visit.refused ? (
          <Tag tone="over">{t('visits.refused')}</Tag>
        ) : failed > 0 ? (
          <Tag tone="problem">{t('visits.failed', { count: failed })}</Tag>
        ) : null}
        <time className={names.muted} dateTime={last} title={[...new Set([first, last].map(dateTime))].join(' – ')}>
          {count > 1 && first !== last ? t('visits.period', { last: when(last), first: when(first) }) : when(last)}
        </time>
      </span>
    </li>
  );
}
