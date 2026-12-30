import { ChevronDown, ChevronRight, Hammer, Play, RotateCcw, Square, Workflow as WorkflowIcon } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { JobLog, RunJob, Workflow } from '../../api/types';
import { useI18n } from '../../i18n';
import type { Resource } from '../../lib/useResource';
import { useWork } from '../../logic/handover';
import { useFindable } from '../../logic/find';
import type { HubProps } from '../../logic/hosting';
import { isOver, useRun, useRuns, type RunsState } from '../../logic/runs';
import { useKit } from '../../parts/kit';
import { GitHubLink } from '../../parts/OutLink';
import { Unfold } from '../../parts/Unfold';
import { FindBar, FindLoading } from '../find/FindBar';
import type { SectionProps } from './GitHubView';
import { PagedList, StateTag, useDuration } from './parts';
import './runs.css';

export function Runs({ head, ...hub }: SectionProps) {
  const { t, ago } = useI18n();
  const { Empty, Panes, Row, names, useShowRight } = useKit();
  const showRight = useShowRight();
  const state = useRuns(hub);
  const { list, chosen } = state;
  return (
    <Panes
      head={head}
      rightKey={String(chosen)}
      rightLabel={t('run.detail')}
      left={
        <>
          {state.canFilter && (
            <label className={names.check}>
              <input type="checkbox" checked={state.onlyHere} onChange={(event) => state.setOnlyHere(event.target.checked)} />
              {t('run.only_here', { branch: hub.status.branch ?? '' })}
            </label>
          )}
          {state.startable.length > 0 && hub.repository.can_write && <StartForm state={state} />}
          <PagedList list={list} label={t('hub.runs')} empty={<p className={names.muted}>{t('run.empty')}</p>}>
            {list.all.map((run) => (
              <Row
                key={run.id}
                current={run.id === chosen}
                title={run.title}
                marks={<StateTag state={run.state} />}
                note={`${run.workflow} #${run.number} · ${run.branch ?? ''} · ${ago(run.started_at)}`}
                onOpen={() => {
                  state.choose(run.id);
                  showRight();
                }}
              />
            ))}
          </PagedList>
        </>
      }
      right={
        chosen !== null ? (
          <RunView key={chosen} hub={hub} id={chosen} onChanged={list.reload} />
        ) : (
          <Empty icon={WorkflowIcon} title={t(state.noWorkflows ? 'run.no_workflows' : 'run.empty')}>
            {state.noWorkflows && <p className={names.muted}>{t('run.no_workflows_text')}</p>}
          </Empty>
        )
      }
    />
  );
}

function StartForm({ state }: { state: RunsState }) {
  const { t } = useI18n();
  const { Button, Disclose, Field, names } = useKit();
  const [id, setId] = useState(state.startable[0]!.id);
  const [branch, setBranch] = useState(state.branches[0] ?? '');
  const workflow = state.startable.find((item: Workflow) => item.id === id) ?? state.startable[0]!;
  return (
    <Disclose summary={t('run.start_title')}>
      <form
        className={names.stack}
        onSubmit={(event) => {
          event.preventDefault();
          void state.start(workflow, branch);
        }}
      >
        <Field label={t('run.workflow')}>
          <select className={names.input} value={workflow.id} onChange={(event) => setId(Number(event.target.value))}>
            {state.startable.map((item) => (
              <option key={item.id} value={item.id}>
                {item.name}
              </option>
            ))}
          </select>
        </Field>
        <Field label={t('run.branch')} hint={t('run.start_hint')}>
          <select className={names.input} value={branch} onChange={(event) => setBranch(event.target.value)}>
            {state.branches.map((name) => (
              <option key={name}>{name}</option>
            ))}
          </select>
        </Field>
        <div className={names.row}>
          <Button type="submit" kind="primary" icon={Play} busy={state.busy === 'start'}>
            {t('run.start')}
          </Button>
        </div>
      </form>
    </Disclose>
  );
}

export function RunView({ hub, id, onChanged }: { hub: HubProps; id: number; onChanged: () => Promise<void> }) {
  const { t, dateTime } = useI18n();
  const { Button, Loading, Problem, names } = useKit();
  const duration = useDuration();
  const state = useRun(hub, id, onChanged);
  const { detail, busy } = state;
  const work = useWork(hub.project);
  if (!detail.data) return detail.error ? <Problem error={detail.error} onRetry={detail.reload} /> : <Loading />;
  const { run } = detail.data;
  return (
    <>
      <div className={names.stack}>
        <div className="hub-line">
          <h2>{run.title}</h2>
          <span className="run-links">
            <StateTag state={run.state} />
            <GitHubLink href={run.url} label={t('hub.open_page')} />
          </span>
        </div>
        <p className={names.muted}>
          {run.workflow} #{run.number}
          {run.attempt > 1 && ` · ${t('run.attempt', { number: run.attempt })}`} · {run.branch} ·{' '}
          <span className={`${names.mono} no-break`}>{run.commit.slice(0, 8)}</span> · {run.actor} · {dateTime(run.started_at)}
        </p>
        <div className={`${names.row} run-actions`}>
          {run.state === 'failed' && (
            <Button icon={Hammer} onClick={() => work.run(run, state.jobs, hub.status.branch)}>
              {t('work.fix')}
            </Button>
          )}
          {hub.repository.can_write && isOver(run.state) && (
            <>
              {state.canRerunFailed && (
                <Button kind="caution" icon={RotateCcw} busy={busy === 'failed'} onClick={() => void state.rerun(true)}>
                  {t('run.rerun_failed')}
                </Button>
              )}
              <Button kind="caution" icon={RotateCcw} busy={busy === 'all'} onClick={() => void state.rerun(false)}>
                {t('run.rerun')}
              </Button>
            </>
          )}
          {hub.repository.can_write && !isOver(run.state) && (
            <Button kind="caution" icon={Square} busy={busy === 'cancel'} onClick={() => void state.cancel()}>
              {t('run.cancel')}
            </Button>
          )}
        </div>
        {run.state === 'approval' && <p className={names.muted}>{t('run.approval_hint')}</p>}
        {hub.repository.private && <p className={names.muted}>{t('run.minutes_hint')}</p>}
      </div>
      <ul className="jobs" aria-label={t('run.jobs')}>
        {state.jobs.map((job) => (
          <li key={job.id}>
            <JobRow job={job} open={job === state.job} time={duration(job.started_at, job.completed_at)} onToggle={() => state.toggle(job)} />
            <Unfold>
              {job === state.job && (
                <div className="job-body">
                  <ol className="steps">
                    {job.steps.map((step) => (
                      <li key={step.number}>
                        <span>{step.name}</span>
                        <StateTag state={step.state} />
                      </li>
                    ))}
                  </ol>
                  {state.log ? <Log jobId={job.id} log={state.log} /> : <p className={names.muted}>{t('run.log_later')}</p>}
                </div>
              )}
            </Unfold>
          </li>
        ))}
      </ul>
    </>
  );
}

function JobRow({ job, open, time, onToggle }: { job: RunJob; open: boolean; time: string; onToggle: () => void }) {
  const { names } = useKit();
  const Fold = open ? ChevronDown : ChevronRight;
  return (
    <button type="button" className="job" aria-expanded={open} onClick={onToggle}>
      <Fold size={16} aria-hidden />
      <span className="job__name">{job.name}</span>
      <span className={names.muted}>{time}</span>
      <StateTag state={job.state} />
    </button>
  );
}

/** The end of the log, because that is where it says what went wrong. */
function Log({ jobId, log }: { jobId: number; log: Resource<JobLog> }) {
  const { t } = useI18n();
  const { Button, Problem, names } = useKit();
  const box = useRef<HTMLDivElement>(null);
  const waiting = useFindable(box, { slot: 'ci-log', fileKey: String(jobId), priority: 5 });
  const { data } = log;
  const toError = () => {
    const first = box.current?.querySelector<HTMLElement>('[data-kind-of=error]');
    if (first && box.current) box.current.scrollTop = first.offsetTop - box.current.clientHeight / 3;
  };
  useEffect(toError, [data]);
  if (!data) return log.error ? <Problem error={log.error} onRetry={log.reload} /> : <FindLoading target={waiting} />;
  const errors = data.lines.filter((line) => line.kind === 'error').length;
  return (
    <>
      <div className={names.row}>
        <span className={names.muted}>{t(data.truncated ? 'run.log_end' : 'run.log_lines', { count: data.lines.length })}</span>
        {errors > 0 && (
          <Button kind="quiet" onClick={toError}>
            {t('run.to_error', { count: errors })}
          </Button>
        )}
      </div>
      <FindBar slot="ci-log" />
      <div className="log" ref={box} tabIndex={0} role="region" aria-label={t('run.log')}>
        {data.lines.map((line, at) => (
          <div key={at} data-kind-of={line.kind === 'text' ? undefined : line.kind}>
            {line.kind === 'error' && <strong>{t('run.error_mark')} </strong>}
            {line.text || ' '}
          </div>
        ))}
      </div>
    </>
  );
}
