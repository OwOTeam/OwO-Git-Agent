import { RotateCcw, Save, Settings } from 'lucide-react';
import { useShell } from '../../logic/shell';
import { WritingField } from '../WritingField';
import type { Agent, TaskPermission } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENT_NAMES } from '../../logic/agents';
import type { TasksState } from '../../logic/tasks';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import { useProjectModel } from '../../logic/agentModels';
import { ModelFields } from './ModelFields';
import { TaskReserve } from '../Reserve';

const PERMISSIONS: TaskPermission[] = ['plan', 'manual', 'auto', 'full'];

/** What, who, how far it may go, and what comes afterwards: a part for each, in two columns where there is room. */
export function NewTaskForm({ state }: { state: TasksState }) {
  const { t } = useI18n();
  const { Button, Card, Field, Note, Views, names } = useKit();
  const { choice, change, check, text, setText, all, model, setModel } = state;
  const { openSettings } = useShell();
  const kept = useProjectModel(state.project, choice.agent);
  return (
    <form
      className="new-task"
      onSubmit={(event) => {
        event.preventDefault();
        void state.begin();
      }}
    >
      <h2>{t('task.new')}</h2>
      <div className="new-task__parts" tabIndex={0} role="region" aria-label={t('task.new')}>
        <Card title={t('task.what')}>
          <WritingField
            className={names.input}
            data-kept
            rows={7}
            value={text}
            aria-label={t('task.what')}
            placeholder={t('task.example')}
            onChange={(event) => setText(event.target.value)}
          />
          {!text.trim() && <p className={names.muted}>{t('task.needs_text')}</p>}
        </Card>
        <Card title={t('task.who')}>
          <Views
            label={t('task.agent')}
            value={choice.agent}
            options={(['codex', 'claude'] as Agent[]).map((id) => ({ id, label: AGENT_NAMES[id] }))}
            onChange={(id) => change({ agent: id as Agent })}
          />
          {state.missing && (
            <div className={names.row} data-task-agent={choice.agent}>
              <span role="status">{t(state.missing)}</span>
              <Button icon={Settings} onClick={() => openSettings('models')}>{t('settings.models')}</Button>
            </div>
          )}
          <Unfold>{state.reserve && <TaskReserve plan={state.reserve} />}</Unfold>
          <p className={names.muted}>{t(choice.tree ? 'task.reads_tree' : 'task.reads', { agent: AGENT_NAMES[choice.agent] })}</p>
          <ModelFields key={choice.agent} agent={choice.agent} project={state.project} value={model} next={state.nextModel} onChange={setModel} />
          <Unfold>
            {(model || kept.own) && (
              <div className={names.row}>
                {model && (
                  <Button icon={Save} busy={kept.busy} disabled={state.lacksModel} onClick={() => void kept.save(model).then(() => setModel(null))}>
                    {t('model.keep')}
                  </Button>
                )}
                {!model && kept.own && (
                  <Button icon={RotateCcw} busy={kept.busy} onClick={() => void kept.save(null)}>
                    {t('model.forget')}
                  </Button>
                )}
              </div>
            )}
          </Unfold>
        </Card>
        <Card title={t('task.may')}>
          <Views
            label={t('task.permission')}
            value={choice.permission}
            options={PERMISSIONS.map((id) => ({ id, label: t(`task.permission_${id}`) }))}
            onChange={(id) => change({ permission: id as TaskPermission })}
          />
          {choice.permission === 'full' ? <Note>{t('task.full_warning')}</Note> : <p className={names.muted}>{t(`task.permission_${choice.permission}_hint`)}</p>}
          <Unfold>
            {choice.permission !== 'plan' && (
              <div className={names.stack}>
                <div className="check-hint">
                  <label className={names.check}>
                    <input type="checkbox" checked={choice.tree} onChange={(event) => change({ tree: event.target.checked })} />
                    {t('task.tree')}
                  </label>
                  <p className={names.muted}>{t(choice.tree ? 'task.tree_on' : 'task.tree_off')}</p>
                </div>
                <label className={names.check}>
                  <input type="checkbox" checked={choice.push} onChange={(event) => change({ push: event.target.checked })} />
                  {t('task.push')}
                </label>
              </div>
            )}
          </Unfold>
        </Card>
        <Unfold>
          {choice.permission !== 'plan' && (
            <Card title={t('task.after')}>
              <label className={names.check}>
                <input type="checkbox" checked={state.checks} onChange={(event) => state.setChecks(event.target.checked)} />
                {t('check.switch')}
              </label>
              <Unfold>
                {state.checks && (
                  <div className="task-check">
                    <Field label={t('check.command')} hint={t(state.lacksCheck ? 'check.missing' : 'check.command_hint')}>
                      <input
                        className={names.input}
                        aria-invalid={state.lacksCheck || undefined}
                        value={check.command}
                        spellCheck={false}
                        placeholder="npm test"
                        onChange={(event) => state.setCheck({ ...check, command: event.target.value })}
                      />
                    </Field>
                    <Field label={t('check.rounds')}>
                      <select
                        className={names.input}
                        value={check.rounds}
                        onChange={(event) => state.setCheck({ ...check, rounds: Number(event.target.value) })}
                      >
                        {[0, 1, 2, 3, 5].map((count) => (
                          <option key={count} value={count}>
                            {count ? t('check.times', { count }) : t('check.never')}
                          </option>
                        ))}
                      </select>
                    </Field>
                  </div>
                )}
              </Unfold>
            </Card>
          )}
        </Unfold>
      </div>
      <div className="new-task__foot">
        {all.length > 0 && <Button onClick={() => state.setWriting(false)}>{t('common.cancel')}</Button>}
        <Button type="submit" kind="primary" busy={state.busy} disabled={state.blocked}>
          {t('task.start_task')}
        </Button>
      </div>
    </form>
  );
}
