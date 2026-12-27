import { Check, Play, Undo2 } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { AGENT_NAMES } from '../../../../logic/agents';
import { useKit } from '../../../../parts/kit';
import { Command } from '../../../code';
import { TaskMark } from '../../../tasks/TasksView';
import '../../../tasks/tasks.css';
import { Asked, Frame, Told, type SceneProps } from '../parts';
import { DIFF, FILES } from '../sample';

/** The branch of the folder that the agent works in. */
const BRANCH = 'task/cart-amounts';

/** Says what to do, watches the agent, looks at the result and accepts it. */
export function TasksScene({ step, beat }: SceneProps) {
  const { t } = useI18n();
  const { Button, Diff, Field, Files, Loading, names } = useKit();
  const isBegun = step > 0 || beat > 1;
  const isReady = step > 0;
  const isAsked = isReady && (beat === 2 || beat === 3);
  const isAccepted = isReady && beat > 3;
  if (!isBegun) {
    return (
      <Frame view="tasks">
        <div className="film-ask">
          <h3>{t('task.what')}</h3>
          <p className="film-wish">{t('film.task_words')}</p>
          <p className={names.muted}>{AGENT_NAMES.claude}</p>
          <label className={names.check}>
            <input type="checkbox" checked readOnly tabIndex={-1} />
            <span>{t('task.tree')}</span>
          </label>
          <div className={names.row}>
            <span data-at="begin">
              <Button kind="primary" icon={Play}>
                {t('task.begin')}
              </Button>
            </span>
          </div>
        </div>
      </Frame>
    );
  }
  // One line after the other, as they come from the agent.
  const course = [
    { name: 'tool_edit', about: 'src/cart.ts' },
    { name: 'tool_edit', about: 'src/cart.css' },
    { name: 'tool_command', about: 'npm test' },
  ].slice(0, isReady || beat > 2 ? 3 : 1);
  return (
    <Frame view="tasks">
      <div className="film-two" data-show={isReady ? 'both' : undefined}>
        <div className="film-course">
          <h3>
            {t('film.made_amount')} <TaskMark state={isAccepted ? 'accepted' : isReady ? 'ready' : 'working'} />
          </h3>
          <p className={names.muted}>
            {AGENT_NAMES.claude} · {BRANCH}
          </p>
          {/* Once it is accepted, there is nothing left to decide. */}
          {isAccepted ? (
            <Told icon={Check}>{t('task.accepted_branch', { branch: BRANCH })}</Told>
          ) : (
            isReady && (
              <div className={names.row}>
                <span data-at="accept">
                  <Button kind="primary" icon={Check}>
                    {t('task.accept')}
                  </Button>
                </span>
                <Button icon={Undo2}>{t('task.discard')}</Button>
              </div>
            )
          )}
          {course.map(({ name, about }) => (
            <p key={about} className="task__tool film-in">
              <span className={names.muted}>{t(`task.${name}`)}</span>
              <code>{name === 'tool_command' ? <Command text={about} /> : about}</code>
            </p>
          ))}
          {!isReady && <Loading label={t('task.working')} />}
        </div>
        <div className="film-detail">
          {isReady ? (
            <div className="film-in">
              <h3>{t('task.changes', { count: FILES.length })}</h3>
              <Files label="" files={FILES} selected={DIFF.path} onSelect={() => {}} />
              <div className="film-diff">
                <Diff diff={DIFF} />
              </div>
            </div>
          ) : (
            <p className={`film-nothing ${names.muted}`}>{t('film.task_words')}</p>
          )}
        </div>
      </div>
      {isAsked && (
        <Asked title={t('task.accept_title')} line={t('task.accept_text', { branch: BRANCH })} confirm={t('task.accept')}>
          <Field label={t('task.message')}>
            <input className={names.input} readOnly value={t('film.made_amount')} tabIndex={-1} />
          </Field>
        </Asked>
      )}
    </Frame>
  );
}
