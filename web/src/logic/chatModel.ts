import { useMemo, useState } from 'react';
import { api, toApiError, type ApiError } from '../api/client';
import type { ModelChoice, Project, Provider } from '../api/types';
import { useI18n } from '../i18n';
import { canChat, isPassedOn } from '../lib/usage';
import { useResource } from '../lib/useResource';
import { withNames } from './providers';
import { useAction, useShell } from './shell';

export interface Offer {
  provider: Provider;
  models: string[];
  /** Why the list could not be loaded. The model of the settings is offered all the same. */
  error: ApiError | null;
  /** The project must not leave this computer. */
  refused: boolean;
  /** The provider is here, but it runs this model somewhere else. */
  passedOn: (model: string) => boolean;
  /** The same as `refused`, for one model. */
  refuses: (model: string) => boolean;
}

const same = (one: ModelChoice | null, two: ModelChoice | null) =>
  one?.provider === two?.provider && one?.model === two?.model;

/** Which model answers questions about a project. */
export function useChatModel(project: Project) {
  const { t } = useI18n();
  const { settings } = useShell();
  const providers = useResource(`providers:${settings.default_provider}`, () => api.get<Provider[]>('/providers'));
  const all = withNames(providers.data ?? [], t);
  const find = (id: string | null) => all.find((item) => item.id === id);
  const usual = find(settings.default_provider);
  const choice = project.chat_model;
  const text = (name: string | undefined, model: string) => (name ? `${name} · ${model}` : model);
  return {
    loading: providers.loading,
    /** Who answers now. */
    provider: choice?.provider ?? settings.default_provider,
    choice,
    /** The one that answers now. Null if none is set up. */
    current: choice
      ? text(find(choice.provider)?.name, choice.model)
      : usual
        ? text(usual.name, usual.current_model)
        : null,
    usual: usual ? text(usual.name, usual.current_model) : null,
  };
}

/** All models that could answer, and the choice between them. */
export function useModelPicker(project: Project, onDone: () => void) {
  const { t } = useI18n();
  const { changeProject, notify } = useShell();
  const { busy, run } = useAction();
  const [chosen, choose] = useState<ModelChoice | null>(project.chat_model);
  const [search, setSearch] = useState('');
  const offers = useResource('chat-models', async () => {
    const ready = withNames(await api.get<Provider[]>('/providers'), t).filter((item) => item.ready);
    return Promise.all(ready.map((provider) => offerOf(provider, project)));
  });
  const shown = useMemo(() => {
    const wanted = search.trim().toLowerCase();
    const fits = (model: string) => model.toLowerCase().includes(wanted);
    return (offers.data ?? []).map((offer) => ({ ...offer, models: offer.models.filter(fits) }));
  }, [offers.data, search]);
  return {
    offers,
    shown,
    /** Few enough to see all of them at once otherwise. */
    searchable: (offers.data ?? []).flatMap((offer) => offer.models).length > 12,
    search,
    setSearch,
    chosen,
    choose,
    isChosen: (choice: ModelChoice | null) => same(chosen, choice),
    busy: busy !== null,
    save: () =>
      run('model', async () => {
        await changeProject(project, { chat_model: chosen });
        notify({ tone: 'ok', title: chosen ? t('model.saved', { model: chosen.model }) : t('model.saved_usual') });
        onDone();
      }),
  };
}

async function offerOf(provider: Provider, project: Project): Promise<Offer> {
  const localOnly = project.ai_policy === 'local_only';
  const refused = localOnly && !provider.local;
  const passedOn = (model: string) => provider.local && isPassedOn(model);
  const kept = project.chat_model?.provider === provider.id ? [project.chat_model.model] : [];
  const known = [provider.current_model, ...kept];
  const offer = (names: string[], error: ApiError | null): Offer => ({
    provider,
    models: [...new Set([...known, ...names.filter(canChat).sort()])],
    error,
    refused,
    passedOn,
    refuses: (model) => refused || (localOnly && passedOn(model)),
  });
  try {
    return offer(refused ? [] : await api.get<string[]>(`/providers/${provider.id}/models`), null);
  } catch (error) {
    return offer([], toApiError(error));
  }
}
