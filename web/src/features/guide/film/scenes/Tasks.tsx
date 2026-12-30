import { ArrowUp, Check, FolderGit2, HardDrive, ShieldCheck, Undo2 } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { useKit } from '../../../../parts/kit';
import '../../../../parts/dropped.css';
import { Command } from '../../../code';
import { TaskMark } from '../../../tasks/TasksView';
import '../../../tasks/tasks.css';
import { Asked, Frame, Told, type SceneProps } from '../parts';
import { DIFF, FILES } from '../sample';

/** The branch of the folder that the agent works in. */
const BRANCH = 'task/cart-amounts';
const MODEL = 'qwen3:8b · Ollama';

/** Says what to do, watches the agent, looks at the result and accepts it. */
export function TasksScene({ step, beat: moment, still }: SceneProps) {
  const { t } = useI18n();
  const { Button, Diff, Field, Files, Loading, names } = useKit();
  const beat = still ? (step === 0 ? 1 : 3) : moment;
  const isBegun = step > 0 || beat > 1;
  const isReady = step > 0;
  const isAsked = isReady && (beat === 2 || beat === 3);
  const isAccepted = isReady && beat > 3;
  if (!isBegun) {
    return (
      <Frame view="board" boardPart="tasks">
        <div className="film-ask">
          <h3>{t('task.what')}</h3>
          <div className="task-box">
            <div className="task-box__ground">
              <p className="film-said">{t('film.task_words')}</p>
              <div className="task-box__tools">
                <div className="chips">
                  <span className="chip"><ShieldCheck size={16} aria-hidden />{t('task.permission_auto')}</span>
                </div>
                <div className="task-box__end">
                  <span className="chip"><HardDrive size={16} aria-hidden />{MODEL}</span>
                  <span className="task-box__send" data-at="begin" title={t('task.start_task')}><ArrowUp size={18} strokeWidth={2.25} aria-hidden /></span>
                </div>
              </div>
            </div>
            <div className="task-box__under">
              <span className="chip"><FolderGit2 size={16} aria-hidden />{t('task.tree')}</span>
              <p className={names.muted}>{t('task.payer_local')}</p>
            </div>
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
    <Frame view="board" boardPart="tasks">
      <div className="film-two" data-show={isReady ? 'both' : undefined}>
        <div className="film-course">
          <h3>
            {t('film.made_amount')} <TaskMark state={isAccepted ? 'accepted' : isReady ? 'ready' : 'working'} />
          </h3>
          <p className={names.muted}>
            {MODEL} · {BRANCH}
          </p>
          {isReady && !isAccepted && (
            <div className={names.row}>
              <span data-at="accept">
                <Button kind="primary" icon={Check}>
                  {t('task.accept_result')}
                </Button>
              </span>
              <Button kind="remove" icon={Undo2}>{t('task.discard')}</Button>
            </div>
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
        <Asked title={t('task.accept_title')} line={t('task.accept_text', { branch: BRANCH })} confirm={t('task.accept_result')}>
          <Field label={t('task.message')}>
            <input className={names.input} readOnly value={t('film.made_amount')} tabIndex={-1} />
          </Field>
        </Asked>
      )}
      {isAccepted && <Told icon={Check}>{t('task.accepted_branch', { branch: BRANCH })}</Told>}
    </Frame>
  );
}
