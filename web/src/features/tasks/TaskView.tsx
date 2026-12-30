import { Check, EqualApproximately, Trash2, Undo2, X } from 'lucide-react';
import type { Project, Task, TaskStep } from '../../api/types';
import { useI18n } from '../../i18n';
import { taskCost } from '../../logic/taskList';
import { isCommandTool, taskCommandDetails } from '../../logic/taskCommands';
import { isClosed, useTask, useTaskDiff, type TaskControl } from '../../logic/tasks';
import { useRef, useState } from 'react';
import { useKit } from '../../parts/kit';
import { RESULTS, STEPS } from '../../parts/results';
import { isAsChosen } from '../../lib/agentModels';
import { Answer } from '../chats/Answer';
import { Command } from '../code';
import { ChangedFiles } from '../files/ChangedFiles';
import { CheckWaits } from '../queue/CheckWaits';
import { RehearsalView } from '../rehearsal/RehearsalView';
import { Difference } from '../submodules/StepView';
import { ModelPanel } from './ModelPanel';
import { RouteStatus } from './ProviderModels';
import { TaskBox } from './TaskBox';
import { TaskCommand, TaskOutput } from './TaskCommand';
import { TaskMark } from './TasksView';
import { useQuestionInSight } from './useQuestionInSight';
import { stoppedAtReserve } from '../../lib/reserve';
import { TaskReserve } from '../Reserve';
import { Unfold } from '../../parts/Unfold';

/** The command that checks the work. Unlike a step of the agent it says whether all of it is right. */
const CHECKS = { done: RESULTS.passed, failed: RESULTS.failed, refused: RESULTS.cancelled };

/** The course of a task, its result, and what can be done with it. */
export function TaskView({ project, id, onChanged }: { project: Project; id: string; onChanged: () => Promise<void> }) {
  const { Loading, Problem } = useKit();
  const control = useTask(project, id, onChanged);
  const { task } = control;
  if (!task.data) return task.error ? <Problem error={task.error} onRetry={task.reload} /> : <Loading />;
  // Another task begins at its own top.
  return <Course key={id} project={project} data={task.data} control={control} />;
}

const isOpen = (step: TaskStep) => (step.kind === 'request' || step.kind === 'git') && step.allowed === null;

function Course({ project, data, control }: { project: Project; data: Task; control: TaskControl }) {
  const { t, compact, money } = useI18n();
  const { Button, Loading, Note, Tag, names } = useKit();
  const { active, busy } = control;
  const view = useRef<HTMLDivElement>(null);
  const question = data.steps.findIndex(isOpen);
  useQuestionInSight(view, question < 0 ? null : String(question));
  const closed = isClosed(data.state);
  const lastSaid = data.steps.findLastIndex((step) => step.kind === 'agent');
  const onlyReplied = data.result === 'nothing_done';
  const lastProblem = onlyReplied ? data.steps.findLastIndex((step) => step.kind === 'problem' && step.code === 'nothing_done') : -1;
  const used = data.tokens.input + data.tokens.cached + data.tokens.cache_write + data.tokens.output;
  return (
    <div ref={view} className="task">
      <header className="task__head">
        <div className="task__title">
          <h2 data-copyable>{data.title}</h2>
          {stoppedAtReserve(data) ? <Tag tone="warning">{t('reserve.paused')}</Tag> : <TaskMark state={data.state} />}
        </div>
        <p className={names.muted}>
          {control.taskLabel(data)} · {t(`task.permission_${data.permission}`)}
          {data.route && ` · ${taskCost(data, t, money)}`}
          {data.tree && ` · ${data.tree.branch}`}
          {used > 0 && ` · ${t('usage.tokens', { count: used, number: compact(used) })}`}
        </p>
        {!data.route && <ModelLine task={data} />}
        <div className={names.row}>
          {!active && !closed && (
            <>
              {control.canAdopt && <Button kind="primary" icon={Check} busy={busy === 'accept'} onClick={() => void control.accept()}>
                {t('task.accept_result')}
              </Button>}
              <Button kind="remove" icon={Undo2} busy={busy === 'discard'} onClick={() => void control.discard()}>
                {t('task.discard')}
              </Button>
            </>
          )}
          {closed && (
            <Button kind="remove" icon={Trash2} busy={busy === 'remove'} onClick={() => void control.remove()}>
              {t('task.remove')}
            </Button>
          )}
        </div>
      </header>
      <ol className="task__steps" aria-label={t('task.course')} aria-live="polite">
        {data.steps.map((step, at) => at !== lastProblem && (
          <li key={at} className={`task__step task__step--${step.kind}`} data-asks={at === question || undefined}>
            <Step project={project} step={step} at={at} task={data} control={control} last={!active && at === lastSaid} />
          </li>
        ))}
      </ol>
      {onlyReplied && <Note>{t('error.nothing_done')}</Note>}
      {active && data.state === 'working' && <Loading label={t('task.working')} />}
      {!closed && <Result project={project} task={data} control={control} />}
      {!closed && <Say project={project} task={data} control={control} />}
    </div>
  );
}

/** The model that really works, and the chosen one if that is another. */
function ModelLine({ task }: { task: Task }) {
  const { t } = useI18n();
  const { names } = useKit();
  const works = task.works?.model ?? null;
  const effort = task.works?.effort ?? task.effort;
  const model = works ?? task.model;
  if (!model && !effort) return null;
  return (
    <p className={names.muted} data-copyable>
      {[model && t('model.works', { model }), effort && t('model.works_effort', { effort })].filter(Boolean).join(' · ')}
      {!isAsChosen(task.model, works) && ` · ${t('model.not_chosen', { model: task.model ?? '' })}`}
    </p>
  );
}

/** `last`: what the agent says at the end, which is its result. */
function Step({ project, step, at, task, control, last }: { project: Project; step: TaskStep; at: number; task: Task; control: TaskControl; last: boolean }) {
  const { t, dateTime } = useI18n();
  const { Button, Claim, Note, Tag, names } = useKit();
  const { display, output } = taskCommandDetails(task, at);
  switch (step.kind) {
    case 'user':
      return <p className="task__words">{step.text}</p>;
    case 'agent':
      // Between its steps an agent says many short things. They all have the
      // sign, but only the result has a ground of its own.
      return last ? (
        <Claim>
          <Answer text={step.text} />
        </Claim>
      ) : (
        <div className="task__said">
          <EqualApproximately size={16} role="img" aria-label={t('mark.inf')} />
          <Answer text={step.text} />
        </div>
      );
    case 'tool':
      return (
        <>
          <p className="task__tool">
            <span className={names.muted} title={display?.launcher}>{display?.shell ?? name(step.name, t)}</span>
            <code title={display?.script ?? step.about}>
              {isCommandTool(step.name) ? <Command text={display?.script ?? step.about} /> : step.about}
            </code>
            {step.outcome !== 'done' && (
              <Tag {...STEPS[step.outcome]}>{t(`task.outcome_${step.outcome}`)}</Tag>
            )}
          </p>
          {output && <TaskOutput {...output} />}
        </>
      );
    case 'request': {
      const open = step.allowed === null;
      const title = open ? 'task.asks' : step.allowed ? 'task.allowed' : step.unanswered ? 'task.unanswered' : 'task.refused';
      return (
        <div className="task__request" role={open ? 'alert' : undefined}>
          <p>
            <strong>{t(title, { agent: control.taskLabel(task) })}</strong>{' '}
            {!display && <span className={names.muted}>{name(step.name, t)}</span>}
          </p>
          <pre className={names.raw}>
            {isCommandTool(step.name) ? <TaskCommand text={step.about} display={display} /> : step.about}
          </pre>
          {open && (
            <div className={names.row}>
              <Button
                kind="primary"
                icon={Check}
                busy={control.busy === `${step.id} true`}
                onClick={() => void control.answer(step.id, true)}
              >
                {t('task.allow')}
              </Button>
              <Button icon={X} busy={control.busy === `${step.id} false`} onClick={() => void control.answer(step.id, false)}>
                {t('task.refuse')}
              </Button>
            </div>
          )}
        </div>
      );
    }
    case 'git':
      return (
        <RehearsalView
          step={step}
          agent={control.taskLabel(task)}
          busy={control.busy}
          onAnswer={(allow) => void control.answer(step.id, allow)}
        />
      );
    case 'check': {
      const line = (
        <>
          {t('check.title')} <code>
            <Command text={step.command} />
          </code>
        </>
      );
      return (
        <div className="task__check">
          {step.outcome === 'running' ? (
            <CheckWaits folder={task.tree?.folder ?? project.path}>{line}</CheckWaits>
          ) : (
            <p className="task__tool">
              <span>{line}</span>
              <Tag {...CHECKS[step.outcome]}>{t(`check.${step.outcome}`)}</Tag>
            </p>
          )}
          {/* Nobody needs the output of a check that has passed. If there is one, it says why it did not run. */}
          {step.output && step.outcome === 'done' && <p className={names.muted}>{t('check.reused')}</p>}
          {step.output && step.outcome !== 'done' && <TaskOutput text={step.output} />}
        </div>
      );
    }
    case 'problem':
      if (step.code === 'agent_reserve_reached' && Number.isFinite(Date.parse(step.detail))) {
        return <p>{t('error.agent_reserve_reached')} {t('plan.resets', { time: dateTime(step.detail) })}</p>;
      }
      return (
        <Note>
          <strong>{t(`error.${step.code}`)}</strong>
          {step.detail && <pre className={names.raw}>{step.detail}</pre>}
        </Note>
      );
  }
}

/** Tools have names of their own. The usual ones are said in plain words. */
function name(tool: string, t: (key: string) => string) {
  const known: Record<string, string> = {
    command: 'command', Bash: 'command', PowerShell: 'command',
    edit: 'edit', Edit: 'edit', Write: 'edit', NotebookEdit: 'edit',
    Read: 'read', Grep: 'search', Glob: 'search', web: 'web', WebSearch: 'web', WebFetch: 'web',
  };
  return known[tool] ? t(`task.tool_${known[tool]}`) : tool.replace(/^mcp__/, '').replace('__', ' · ');
}

function Result({ project, task, control }: { project: Project; task: Task; control: TaskControl }) {
  const { t } = useI18n();
  const { Card, Problem, names } = useKit();
  const [path, setPath] = useState<string | null>(null);
  const { changes, active } = control;
  const { file, diff } = useTaskDiff(project, task.id, changes.data, path);
  if (changes.error && !changes.data) return <Problem error={changes.error} onRetry={changes.reload} />;
  if (!changes.data) return null;
  const { files } = changes.data;
  if (!files.length) return active || task.result === 'nothing_done' ? null : <p className={names.muted}>{t('task.no_changes')}</p>;
  const title = t('task.changes', { count: files.length });
  return (
    <>
      <Card>
        <ChangedFiles
          key={task.id}
          title={title}
          label={title}
          files={files}
          selected={file?.path ?? null}
          onSelect={(item) => setPath(item.path)}
        />
      </Card>
      {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
      {diff.data && (
        <>
          {!active && !diff.data.submodule && <p className={names.muted}>{t('task.remark_hint')}</p>}
          <Difference
            project={project}
            task={task.id}
            diff={diff.data}
            onRemark={active ? undefined : (line) => void control.remark(file!.path, line)}
          />
        </>
      )}
    </>
  );
}

/** The same box as for a new task. While the agent works, its button stops it. */
function Say({ project, task, control }: { project: Project; task: Task; control: TaskControl }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { model, setModel, active, reserve, selected, source, catalog, trial } = control;
  const trying = trial === 'running';
  const onlyReplied = task.result === 'nothing_done';
  const before = { model: { model: task.model ?? task.works?.model ?? null, effort: task.effort ?? task.works?.effort ?? null }, level: 'before' as const };
  return (
    <div className="task-say">
      <Unfold>{reserve && <TaskReserve plan={reserve} />}</Unfold>
      <TaskBox
        label={t(onlyReplied ? 'task.say_again' : 'task.say')}
        example={t(active ? 'task.say_later' : 'task.say_next')}
        text={control.words}
        onText={control.setWords}
        model={!active && <ModelPanel project={project} agent={task.agent} value={model} nextOf={() => before} onChange={setModel}
          label={onlyReplied ? t('task.change_model') : undefined}
          disabled={control.busy !== null}
          routed={task.route ? { catalog, selected, only: true, trial, choose: control.setRoute } : undefined} />}
        send={trying ? { label: t('task.try_stop'), busy: false, stop: control.stopTrial } : active
          ? { label: t('task.stop'), busy: control.busy === 'stop', stop: () => void control.stop() }
          : { label: t(onlyReplied ? 'task.say_again' : 'task.send'), busy: control.busy === 'say', disabled: control.blocked }}
        onSend={() => void control.say()}
        under={!active && (control.route
          ? <p className={names.muted}>{t('task.change_starts_fresh')}</p>
          : model && <p className={names.muted}>{t('model.change_costs')}</p>)}
      />
      {selected && !active && (!catalog.loading || trying) && (
        <RouteStatus route={selected} source={source} trial={trial} retryTrial={control.retryTrial}
          boundPayer={control.route ? undefined : task.payer ?? 'unknown'} retry={catalog.error || source?.reason === 'key_unreadable' ? catalog.reload : undefined} />
      )}
    </div>
  );
}
