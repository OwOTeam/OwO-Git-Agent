import { Bot, CircleStop, Eye, MessageCircleQuestion, Plus, Undo2 } from 'lucide-react';
import { useCallback } from 'react';
import type { Project, TaskState } from '../../api/types';
import { useI18n } from '../../i18n';
import { isActive, useTasks } from '../../logic/tasks';
import { useKit } from '../../parts/kit';
import { RESULTS, type Look } from '../../parts/results';
import { NewTaskForm } from './NewTaskForm';
import { TaskView } from './TaskView';
import './tasks.css';

const LOOKS: Record<TaskState, Look> = {
  working: RESULTS.running,
  asking: { icon: MessageCircleQuestion, tone: 'warning' },
  ready: { icon: Eye, tone: 'active' },
  stopped: { icon: CircleStop, tone: 'over' },
  failed: RESULTS.failed,
  accepted: RESULTS.passed,
  discarded: { icon: Undo2, tone: 'over' },
};

export function TaskMark({ state }: { state: TaskState }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  return <Tag {...LOOKS[state]}>{t(`task.state_${state}`)}</Tag>;
}

export const AGENT_NAMES = { claude: 'Claude Code', codex: 'Codex' } as const;

/** Work for Claude Code and Codex: on the left all tasks, on the right one. */
export function TasksView({ project, onChanged }: { project: Project; onChanged: () => Promise<void> }) {
  const { t, ago } = useI18n();
  const { Button, Empty, Loading, Panes, Problem, Row, Rows, names, useShowRight } = useKit();
  const showRight = useShowRight();
  const state = useTasks(project);
  const { list, all, current, writing } = state;
  const { reload } = list;
  const after = useCallback(async () => {
    await Promise.all([reload(), onChanged()]);
  }, [reload, onChanged]);
  if (list.loading) return <Panes left={<Loading />} right={null} />;
  return (
    <Panes
      rightKey={writing ? '+' : (current?.id ?? '')}
      rightLabel={writing ? t('task.new') : current?.title}
      left={
        <>
          <div className={names.row}>
            <Button
              icon={Plus}
              onClick={() => {
                state.setWriting(true);
                showRight();
              }}
            >
              {t('task.new')}
            </Button>
          </div>
          {list.error && <Problem error={list.error} onRetry={list.reload} />}
          {list.data && !all.length && <p className={names.muted}>{t('task.none')}</p>}
          {all.length > 0 && (
            <Rows label={t('tab.tasks')}>
              {all.map((task) => (
                <Row
                  key={task.id}
                  current={!writing && task.id === current?.id}
                  title={task.title}
                  marks={<TaskMark state={task.state} />}
                  note={`${AGENT_NAMES[task.agent]} · ${isActive(task.state) ? t('task.now') : ago(task.updated_at)}`}
                  onOpen={() => {
                    state.choose(task.id);
                    showRight();
                  }}
                />
              ))}
            </Rows>
          )}
        </>
      }
      right={
        writing ? (
          <NewTaskForm state={state} />
        ) : current ? (
          <TaskView key={current.id} project={project} id={current.id} onChanged={after} />
        ) : (
          list.data && <Empty icon={Bot} title={t('task.none')} />
        )
      }
    />
  );
}
