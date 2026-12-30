import { useState } from 'react';
import { FlaskConical, Folder, FolderGit2, Hand, Map, Settings, ShieldCheck, X, Zap, type LucideIcon } from 'lucide-react';
import type { TaskPermission } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENT_NAMES } from '../../logic/agents';
import { useShell } from '../../logic/shell';
import type { TasksState } from '../../logic/tasks';
import { Dropped, Option } from '../../parts/Dropped';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import { TaskReserve } from '../Reserve';
import { ModelPanel, useWeekLeft } from './ModelPanel';
import { RouteStatus } from './ProviderModels';
import { TaskBox } from './TaskBox';

const PERMISSIONS: [TaskPermission, LucideIcon][] = [['plan', Map], ['manual', Hand], ['auto', ShieldCheck], ['full', Zap]];

/** One box: what should be done, and around it how far it may go, how it is checked, who does it and where. */
export function NewTaskForm({ state }: { state: TasksState }) {
  const { t } = useI18n();
  const { Button, Note, Problem, names } = useKit();
  const { project, choice, change, text, setText, all, model, setModel, route, setRoute, catalog, source, trial, stopTrial } = state;
  const { openSettings } = useShell();
  const left = useWeekLeft()(choice.agent);
  const agent = route ? source?.name ?? route.provider : AGENT_NAMES[choice.agent];
  const trying = trial === 'running';
  const writes = choice.permission !== 'plan';
  return (
    <div className="new-task">
      <h2>{t('task.where', { project: project.name })}</h2>
      <TaskBox
        label={t('task.what')}
        example={t('task.example')}
        text={text}
        onText={setText}
        tools={
          <>
            <Permission state={state} disabled={state.busy} />
            {writes && <Check state={state} />}
          </>
        }
        model={
          <ModelPanel
            project={project}
            agent={choice.agent}
            value={model}
            nextOf={state.nextOf}
            onAgent={(agent) => change({ agent })}
            onChange={setModel}
            routed={{ catalog, selected: route, choose: setRoute, trial }}
            disabled={state.busy}
          />
        }
        send={trying ? { label: t('task.try_stop'), busy: false, stop: stopTrial }
          : { label: t('task.start_task'), busy: state.busy, disabled: state.blocked }}
        onSend={() => void state.begin()}
        under={
          <>
            {writes && <Place state={state} />}
            <p className={names.muted}>{[!route && left, t(choice.tree ? 'task.reads_tree' : 'task.reads', { agent })].filter(Boolean).join(' · ')}</p>
          </>
        }
      />
      {route && (!catalog.loading || trying) && (
        <RouteStatus route={route} source={source} trial={trial} retryTrial={state.retryTrial} retry={catalog.error || source?.reason === 'key_unreadable' ? catalog.reload : undefined}
          permissionBlocked={source?.permissions.some((level) => level.permission === choice.permission && !level.available)} />
      )}
      {!route && state.needsCatalog && catalog.error && <Problem error={catalog.error} onRetry={catalog.reload} />}
      <Unfold>{choice.permission === 'full' && <Note>{t('task.full_warning')}</Note>}</Unfold>
      {state.missing && (
        <div className={names.row} data-task-agent={choice.agent}>
          <span role="status">{t(state.missing, { agent })}</span>
          <Button icon={Settings} onClick={() => openSettings('models')}>{t('settings.models')}</Button>
        </div>
      )}
      <Unfold>{state.reserve && <TaskReserve plan={state.reserve} />}</Unfold>
      {all.length > 0 && (
        <div className={names.row}>
          <Button kind="quiet" icon={X} onClick={() => state.setWriting(false)}>{t('common.cancel')}</Button>
        </div>
      )}
    </div>
  );
}

function Permission({ state: { choice, change, route, source }, disabled }: { state: TasksState; disabled: boolean }) {
  const { t } = useI18n();
  const icon = PERMISSIONS.find(([id]) => id === choice.permission)![1];
  return (
    <Dropped icon={icon} label={t('task.permission')} value={<span>{t(`task.permission_${choice.permission}`)}</span>} spoken={t(`task.permission_${choice.permission}`)} hot={choice.permission === 'full'} disabled={disabled}>
      {(close) => (
        <>
          <div role="group" aria-label={t('task.permission')}>
            {PERMISSIONS.map(([id, icon]) => {
              const level = source?.permissions.find(({ permission }) => permission === id);
              const note = route
                ? (level?.available ? t(`task.route_${level.meaning}`) : t(level ? 'error.relay_local_full' : 'task.level_unavailable'))
                : t(id === 'full' ? 'task.full_warning' : `task.permission_${id}_hint`);
              return (
                <Option
                  key={id}
                  icon={icon}
                  title={t(`task.permission_${id}`)}
                  note={note}
                  disabled={!!route && !level?.available}
                  chosen={choice.permission === id}
                  onChoose={() => {
                    change({ permission: id });
                    close();
                  }}
                />
              );
            })}
          </div>
          {choice.permission !== 'plan' && (
            <label className="panel__line">
              <span aria-hidden>{t('task.push')}<small>{t('task.push_hint')}</small></span>
              <input type="checkbox" role="switch" className="switch" aria-label={t('task.push')} checked={choice.push} onChange={(event) => change({ push: event.target.checked })} />
            </label>
          )}
        </>
      )}
    </Dropped>
  );
}

function Check({ state }: { state: TasksState }) {
  const { t } = useI18n();
  const { Field, names } = useKit();
  const { check, checks } = state;
  // An empty field is a mistake once somebody has left it.
  const [left, setLeft] = useState(false);
  const now = !checks ? t('check.off') : check.command.trim() || t('check.missing');
  return (
    <Dropped icon={FlaskConical} label={t('task.after')} value={<span>{now}</span>} spoken={now} hot={state.lacksCheck}>
      {() => (
        <>
          <label className="panel__line">
            <span aria-hidden>{t('check.switch')}<small>{t('check.command_hint')}</small></span>
            <input type="checkbox" role="switch" className="switch" aria-label={t('check.switch')} checked={checks} onChange={(event) => state.setChecks(event.target.checked)} />
          </label>
          <Unfold>
            {checks && (
              <div className="panel__part">
                <Field label={t('check.command')} hint={state.lacksCheck && left ? t('check.missing') : undefined}>
                  <input
                    className={names.input}
                    aria-invalid={(state.lacksCheck && left) || undefined}
                    onBlur={() => setLeft(true)}
                    value={check.command}
                    spellCheck={false}
                    placeholder="npm test"
                    onChange={(event) => state.setCheck({ ...check, command: event.target.value })}
                  />
                </Field>
                <Field label={t('check.rounds')}>
                  <select className={names.input} value={check.rounds} onChange={(event) => state.setCheck({ ...check, rounds: Number(event.target.value) })}>
                    {[0, 1, 2, 3, 5].map((count) => (
                      <option key={count} value={count}>{count ? t('check.times', { count }) : t('check.never')}</option>
                    ))}
                  </select>
                </Field>
              </div>
            )}
          </Unfold>
        </>
      )}
    </Dropped>
  );
}

function Place({ state: { choice, change } }: { state: TasksState }) {
  const { t } = useI18n();
  const places = [
    { tree: true, icon: FolderGit2, title: t('task.tree'), note: t('task.tree_on') },
    { tree: false, icon: Folder, title: t('task.here'), note: t('task.tree_off') },
  ];
  const now = places.find(({ tree }) => tree === choice.tree)!;
  return (
    <Dropped icon={now.icon} label={t('task.place')} value={<span>{now.title}</span>} spoken={now.title}>
      {(close) => (
        <div role="group" aria-label={t('task.place')}>
          {places.map(({ tree, ...place }) => (
            <Option
              key={String(tree)}
              {...place}
              chosen={choice.tree === tree}
              onChoose={() => {
                change({ tree });
                close();
              }}
            />
          ))}
        </div>
      )}
    </Dropped>
  );
}
