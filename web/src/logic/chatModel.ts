import { useState } from 'react';
import { api } from '../api/client';
import type { ModelChoice, Project, Provider } from '../api/types';
import { useI18n } from '../i18n';
import { useModelsChanged } from '../lib/changed';
import { canChat, isPassedOn } from '../lib/usage';
import { useResource } from '../lib/useResource';
import { missingProviderKey } from './models';
import { withNames } from './providers';
import { useAction, useShell } from './shell';

/** Which model answers questions about a project. */
export function useChatModel(project: Project) {
  const { t } = useI18n();
  const { settings } = useShell();
  const providers = useResource(`providers:${settings.default_provider}`, () => api.get<Provider[]>('/providers'));
  useModelsChanged(providers.reload);
  const all = withNames(providers.data ?? [], t);
  const find = (id: string | null) => all.find((item) => item.id === id);
  const usual = find(settings.default_provider);
  const choice = project.chat_model;
  const text = (name: string | undefined, model: string) => (name ? `${name} · ${model}` : model);
  const selection = choice ?? (usual?.current_model ? { provider: usual.id, model: usual.current_model } : null);
  const nameOf = ({ provider, model }: ModelChoice) => text(find(provider)?.name, model);
  return {
    loading: providers.loading,
    /** Who answers now. */
    provider: choice?.provider ?? settings.default_provider,
    selection,
    nameOf,
    /** The one that answers now. Null if none is set up. */
    current: choice ? nameOf(choice) : usual ? text(usual.name, usual.current_model) : null,
  };
}

/** Who could answer, with which of its models, and the choice between them. */
export function useModelPicker(project: Project, onDone: () => void) {
  const { t } = useI18n();
  const { changeProject, notify, settings } = useShell();
  const { busy, run } = useAction();
  const [chosen, setChosen] = useState<ModelChoice | null>(project.chat_model);
  const { data, error, loading, reload } = useResource('chat-providers', () => api.get<Provider[]>('/providers'));
  // The one in use stays on the list, also when its key is gone.
  const named = withNames(data ?? [], t);
  const usual = named.find((item) => item.id === settings.default_provider);
  // Chat can also use a ready provider supplied by the environment.
  const all = named.filter((item) => item.set_up || item.id === project.chat_model?.provider ||
    (item.key_place === 'environment' && item.ready));
  const provider = chosen ? all.find((item) => item.id === chosen.provider) : usual;
  const fallback = usual?.current_model || t('model.none');
  const follow = t('model.usual', { model: usual && provider !== usual ? `${usual.name} · ${fallback}` : fallback });
  const localOnly = project.ai_policy === 'local_only';
  /** The project must not leave this computer. */
  const refuses = (one: Provider) => localOnly && !one.local;
  // Only the selected provider (including the current default) may be asked.
  const unread = provider?.key_unread ?? false;
  const issue = !provider || provider.ready ? null : !provider.current_url ? t('error.ai_not_configured')
    : unread ? t('error.key_unreadable')
    : missingProviderKey(provider, '') ? t('error.ai_key_missing') : null;
  const asked = provider && !issue && !refuses(provider) && (chosen || provider.ready) ? provider : undefined;
  const names = useResource(asked ? `chat-models:${asked.id}` : null, () => api.get<string[]>(`/providers/${asked!.id}/models`));
  const kept = project.chat_model?.provider === provider?.id ? project.chat_model?.model : undefined;
  const model = chosen?.model ?? usual?.current_model ?? '';
  const models = [...new Set([provider?.current_model, kept, ...(names.data ?? []).filter(canChat).sort()])].filter((name) => name !== undefined && name !== '') as string[];
  /** The provider is here, but it runs this model somewhere else. */
  const passedOn = Boolean(provider?.local) && isPassedOn(model);
  const known = models.includes(model);
  return {
    providers: { all, error, loading, reload, refuses },
    provider,
    chosen,
    issue,
    /** The keyring did not answer. It can be asked again. */
    unread,
    usual,
    follow,
    model,
    models: usual ? [follow, ...models] : models,
    /** Why the list could not be loaded. Then the name can be typed. */
    unlisted: names.error,
    asking: names.loading,
    passedOn,
    /** Something was typed that is not on the list. */
    unknown: model.trim() !== '' && !known && !names.error && !names.loading,
    chooseProvider: (id: string) => {
      const next = all.find((item) => item.id === id);
      setChosen(next ? { provider: next.id, model: next.current_model } : null);
    },
    chooseModel: (name: string) => {
      if (name === follow) setChosen(null);
      else if (provider) setChosen({ provider: provider.id, model: name });
    },
    canSave: !chosen || (provider !== undefined && !issue && !refuses(provider) && !(localOnly && passedOn) && (known || (names.error !== undefined && model.trim() !== ''))),
    busy: busy !== null,
    save: () =>
      run('model', async () => {
        await changeProject(project, { chat_model: chosen && { ...chosen, model: chosen.model.trim() } });
        notify({ tone: 'ok', title: chosen ? t('model.saved', { model: chosen.model.trim() }) : t('model.saved_usual') });
        onDone();
      }),
  };
}
