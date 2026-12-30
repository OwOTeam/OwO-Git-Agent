import { Bot, CircleStop, Eye, MessageCircleQuestion, Plus, Undo2 } from 'lucide-react';
import { useCallback, useEffect, useRef } from 'react';
import type { Project, TaskState } from '../../api/types';
import { useI18n } from '../../i18n';
import { taskCost, type TaskList } from '../../logic/taskList';
import { isActive, useTasks } from '../../logic/tasks';
import { useKit, type PanesProps } from '../../parts/kit';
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

/** Work for Claude Code and Codex: on the left all tasks, on the right one. */
export function useTaskPanes(project: Project, list: TaskList, shown: boolean, onChanged: () => Promise<void>): PanesProps {
  const { t, ago, money } = useI18n();
  const { Button, Empty, Loading, Problem, Row, Rows, names, useShowRight } = useKit();
  const showRight = useShowRight();
  const state = useTasks(project, list, shown);
  const { all, current, writing, visit } = state;
  const { reload } = list;
  const after = useCallback(async () => {
    await Promise.all([reload(), onChanged()]);
  }, [reload, onChanged]);
  const reveal = useRef(showRight);
  reveal.current = showRight;
  // On narrow screens the first task replaces the full-width form in the right pane.
  const firstForm = useRef(false);
  const lastVisit = useRef(0);
  const hasList = all.length > 0;
  useEffect(() => {
    if (!shown) return;
    if (hasList && (writing || firstForm.current || lastVisit.current !== visit)) {
      lastVisit.current = visit;
      reveal.current();
    }
    firstForm.current = !hasList && writing;
  }, [hasList, writing, shown, visit]);
  if (list.loading) return { left: <Loading />, right: null };
  if (list.data && !all.length && !list.error) {
    return { pageLabel: t('tab.tasks'), left: <NewTaskForm state={state} /> };
  }
  return {
    rightKey: writing ? '+' : (current?.id ?? ''),
    rightLabel: writing ? t('task.new') : current?.title,
    left: (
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
        {all.length > 0 && (
          <Rows label={t('tab.tasks')}>
            {all.map((task) => (
              <Row
                key={task.id}
                current={!writing && task.id === current?.id}
                title={task.title}
                marks={<TaskMark state={task.state} />}
                note={[state.taskLabel(task), taskCost(task, t, money), task.result && t('error.nothing_done'),
                  isActive(task.state) ? t('task.now') : ago(task.updated_at)].filter(Boolean).join(' · ')}
                onOpen={() => {
                  state.choose(task.id);
                  showRight();
                }}
              />
            ))}
          </Rows>
        )}
      </>
    ),
    right: (
      writing ? (
        <NewTaskForm state={state} />
      ) : current ? (
        <TaskView key={current.id} project={project} id={current.id} onChanged={after} />
      ) : (
        list.data ? <Empty icon={Bot} title={t('task.none')} /> : null
      )
    ),
  };
}
