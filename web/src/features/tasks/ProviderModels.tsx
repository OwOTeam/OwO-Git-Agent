import { RefreshCw } from 'lucide-react';
import type { TaskPayer, TaskRoute, TaskSource } from '../../api/types';
import { useI18n, type Translate } from '../../i18n';
import { isPassedOn, runsWhere } from '../../lib/usage';
import { asksConsent, failedTrial, needsLocalCheck, routeReason, sameRoute, unavailableModel, type ListedSource, type resultFor } from '../../logic/taskModels';
import { Option } from '../../parts/Dropped';
import { useKit } from '../../parts/kit';

type Trial = ReturnType<typeof resultFor>;

function facts(t: Translate, source: TaskSource, model = source.models[0]?.model, bound?: TaskPayer, compact = false) {
  const payer = bound ?? source.models.find((row) => row.model === model)?.payer ??
    (model && isPassedOn(model) ? 'metered' : source.payer);
  const word = bound === 'unknown' ? 'usage.unknown'
    : payer === 'metered' && compact ? 'task.payer_metered_short' : `task.payer_${payer}`;
  return `${t(runsWhere(source, model))} · ${t(word)}`;
}

export function SourceFacts({ source, id }: { source: TaskSource; id: string }) {
  const { t } = useI18n();
  return <small id={id} title={facts(t, source)}>{facts(t, source, undefined, undefined, true)}</small>;
}

export function ProviderModels({ source, selected, query, expanded, trial, onChoose }: {
  source: ListedSource;
  selected: TaskRoute | null;
  query: string;
  expanded: boolean;
  trial: Trial;
  onChoose: (model: string) => void;
}) {
  const { t } = useI18n();
  const { Loading, names } = useKit();
  const rows = source.models.filter(({ model }) => !query || `${source.name} ${model}`.toLowerCase().includes(query));
  const reasonKey = (code: string) => code === 'ai_local_only' ? 'task.local_only' : `error.${code}`;
  const sourceReason = source.reason && t(reasonKey(source.reason));
  return (
    <section role="group" aria-label={t('model.offers', { agent: source.name })}>
      <h3>{source.name}</h3>
      {sourceReason && <p className={`${names.muted} model-panel__note`}>{sourceReason}</p>}
      {rows.map((row) => {
        const chosen = sameRoute(selected, { provider: source.id, model: row.model });
        const outcome = chosen && typeof trial === 'object' ? trial : row.trial;
        const reason = routeReason(source, row.model);
        const checkLocally = !source.expanded && needsLocalCheck(source, row.model);
        const note = outcome && outcome.result !== 'unavailable'
          ? t(outcome.result === 'yes' ? 'task.trial_verified' : `task.trial_${outcome.result}`)
          : checkLocally && !source.reason ? t('task.verify_local')
          : reason && reason !== source.reason ? t(reasonKey(reason)) : null;
        const differs = runsWhere(source, row.model) !== runsWhere(source, source.models[0]?.model);
        return (
          <Option key={row.model} title={row.model} chosen={chosen}
            note={note || (differs ? facts(t, source, row.model) : null)}
            disabled={unavailableModel(source, row.model, checkLocally && asksConsent(source.reason)) || outcome?.result === 'unsupported'}
            onChoose={() => onChoose(row.model)} />
        );
      })}
      {expanded && source.loading && <Loading label={t('model.loading')} />}
      {expanded && source.list_error && <p className={`${names.muted} model-panel__note`}>{t(`error.${source.list_error}`)}</p>}
      {expanded && !source.loading && !source.models.length && !sourceReason && !source.list_error && (
        <p className={`${names.muted} model-panel__note`}>{t('task.no_source_models')}</p>
      )}
    </section>
  );
}

export function RouteStatus({ route, source, trial, retry, retryTrial, permissionBlocked, boundPayer }: {
  route: TaskRoute;
  source?: ListedSource;
  trial: Trial;
  retry?: () => void;
  retryTrial: () => void;
  permissionBlocked?: boolean;
  boundPayer?: TaskPayer;
}) {
  const { t } = useI18n();
  const { Button, Loading, names } = useKit();
  const cached = source?.models.find((row) => row.model === route.model)?.trial ?? undefined;
  const result = trial ?? cached;
  const reason = source && (source.expanded || !needsLocalCheck(source, route.model)) && routeReason(source, route.model);
  const issue = !source && !retry ? t('task.provider_missing')
    : reason && !asksConsent(reason) && !failedTrial(result) ? t(reason === 'ai_local_only' ? 'task.local_only' : `error.${reason}`) : null;
  const warning = !boundPayer && typeof result === 'object' && result.warnings.includes('small_context');
  if (result === 'running') {
    return <Loading label={t('task.trial_running')} />;
  }
  return (
    <div className={`task-route-status ${names.muted}`} role="status">
      {source ? <small>{facts(t, source, route.model, boundPayer)}</small>
        : boundPayer && <small>{t(boundPayer === 'unknown' ? 'usage.unknown' : `task.payer_${boundPayer}`)}</small>}
      {issue && <p>{issue}</p>}
      {permissionBlocked && <p>{t('error.relay_local_full')}</p>}
      {!retry && typeof result === 'object' && result.result === 'no' && !permissionBlocked &&
        <Button type="button" icon={RefreshCw} onClick={retryTrial}>{t('common.try_again')}</Button>}
      {retry && <Button type="button" icon={RefreshCw} onClick={retry}>{t('common.try_again')}</Button>}
      {typeof result === 'object' && (result.result !== 'yes' || !boundPayer) && (
        <p title={result.reason ? t(`error.${result.reason}`) : undefined}>{t(`task.trial_${result.result}`)}</p>
      )}
      {result === 'stopped' && <p>{t('task.trial_stopped')}</p>}
      {warning && <p>{t('task.small_context', { tokens: result.context.tokens })}</p>}
    </div>
  );
}
