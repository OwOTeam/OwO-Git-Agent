import { WritingField } from '../WritingField';
import type { Agent, TaskPermission } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENT_NAMES } from '../../logic/agents';
import type { TasksState } from '../../logic/tasks';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import { useProjectModel } from '../../logic/agentModels';
import { ModelFields } from './ModelFields';

const PERMISSIONS: TaskPermission[] = ['plan', 'manual', 'auto', 'full'];

export function NewTaskForm({ state }: { state: TasksState }) {
  const { t } = useI18n();
  const { Button, Choice, Field, Note, Views, names } = useKit();
  const { choice, change, check, text, setText, all, model, setModel } = state;
  const kept = useProjectModel(state.project, choice.agent);
  return (
    <form
      className={names.stack}
      onSubmit={(event) => {
        event.preventDefault();
        void state.begin();
      }}
    >
      <h2>{t('task.new')}</h2>
      <Field label={t('task.what')}>
        <WritingField
          className={names.input}
          rows={5}
          value={text}
          placeholder={t('task.example')}
          onChange={(event) => setText(event.target.value)}
        />
      </Field>
      <Choice
        label={t('task.agent')}
        hint={t(choice.tree ? 'task.reads_tree' : 'task.reads', { agent: AGENT_NAMES[choice.agent] })}
      >
        <Views
          label={t('task.agent')}
          value={choice.agent}
          options={(['codex', 'claude'] as Agent[]).map((id) => ({ id, label: AGENT_NAMES[id] }))}
          onChange={(id) => change({ agent: id as Agent })}
        />
      </Choice>
      <ModelFields key={choice.agent} agent={choice.agent} project={state.project} value={model} next={state.nextModel} onChange={setModel} />
      <Unfold>
        {(model || kept.own) && (
          <div className={names.row}>
            {model && (
              <Button busy={kept.busy} disabled={state.lacksModel} onClick={() => void kept.save(model).then(() => setModel(null))}>
                {t('model.keep')}
              </Button>
            )}
            {!model && kept.own && (
              <Button busy={kept.busy} onClick={() => void kept.save(null)}>
                {t('model.forget')}
              </Button>
            )}
          </div>
        )}
      </Unfold>
      <Choice label={t('task.permission')} hint={t(`task.permission_${choice.permission}_hint`)}>
        <Views
          label={t('task.permission')}
          value={choice.permission}
          options={PERMISSIONS.map((id) => ({ id, label: t(`task.permission_${id}`) }))}
          onChange={(id) => change({ permission: id as TaskPermission })}
        />
      </Choice>
      <Unfold>{choice.permission === 'full' && <Note>{t('task.full_warning')}</Note>}</Unfold>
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
      <Unfold className={names.stack}>
        {choice.permission !== 'plan' && (
          <>
            <label className={names.check}>
              <input type="checkbox" checked={state.checks} onChange={(event) => state.setChecks(event.target.checked)} />
              {t('check.switch')}
            </label>
            <Unfold>
              {state.checks && (
                <div className="task-check">
                  <Field label={t('check.command')} hint={t('check.command_hint')}>
                    <input
                      className={names.input}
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
          </>
        )}
      </Unfold>
      <div className={names.row}>
        <Button type="submit" kind="primary" busy={state.busy} disabled={!text.trim() || state.lacksCheck || state.lacksModel}>
          {t('task.begin')}
        </Button>
        {all.length > 0 && <Button onClick={() => state.setWriting(false)}>{t('common.cancel')}</Button>}
        {state.lacksCheck && <span className={names.muted}>{t('check.missing')}</span>}
        {state.lacksModel && <span className={names.muted}>{t('model.name_missing')}</span>}
      </div>
    </form>
  );
}
