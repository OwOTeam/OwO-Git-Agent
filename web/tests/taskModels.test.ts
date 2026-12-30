import { expect, test, vi } from 'vitest';
import { api } from '../src/api/client';
import type { NewTask, TaskPreview, TaskSource, TaskSummary } from '../src/api/types';
import { blockedRoute, canAdopt, unavailableModel, needsLocalCheck, routedWish, routeWarnings, taskLabel, taskSources, tryTools } from '../src/logic/taskModels';
import { taskCost, tasksWaiting } from '../src/logic/taskList';
import { translate } from '../src/i18n';

vi.mock('../src/logic/shell', () => ({}));

test('only tasks that need a reply or review are counted in the board', () => {
  const states = ['asking', 'ready', 'working', 'failed', 'stopped', 'accepted', 'discarded'] as const;
  expect(tasksWaiting(states.map((state) => ({ state })))).toBe(2);
  expect(tasksWaiting()).toBe(0);
});

const route = { provider: 'custom', model: 'writer' };
const context = { tokens: 8192, known: true };
const source: TaskSource = {
  id: route.provider, name: 'My gateway', agent: 'codex', available: true, reason: null,
  payer: 'metered', local: false, this_computer: false, list_error: null,
  models: ['writer', 'reader', 'text-embedding-3-small'].map((model) => ({
    model, payer: 'metered', context, trial: null, reason: null, available: true,
  })),
  permissions: [{ permission: 'full', meaning: 'full', available: false },
    { permission: 'auto', meaning: 'edit_in_folder', available: true }],
};
const preview: TaskPreview = {
  agent: 'codex', route, permission: 'auto', name: source.name, payer: 'metered',
  trial: null, context, will_try: true, warnings: ['tries_tools', 'small_context'], seen_route: 'shown',
};

test('a provider is a distinct source even when it shares an executor', () => {
  const all = { revision: 1, sources: [{ ...source, id: 'chatgpt' }, source], last: route };
  expect(taskSources(all)).toHaveLength(1);
  expect(taskSources(all, 'GATEWAY')[0]?.models.map((m) => m.model)).toEqual(['writer', 'reader']);
  expect(taskSources(all, 'writ')[0]?.models.map((m) => m.model)).toEqual(['writer']);
  expect(taskSources(all, 'missing')).toEqual([]);
  expect(taskLabel({ agent: 'codex', route, provider_name: source.name })).toBe('writer · My gateway');
  expect(taskLabel({ agent: 'claude' })).toBe('Claude Code');
});

test('a saved choice stays visible even when its name would normally be filtered out', () => {
  const saved = { provider: source.id, model: 'text-embedding-3-small' };
  const catalog = { revision: 1, sources: [source], last: null };
  expect(taskSources(catalog)[0]?.models).toHaveLength(2);
  expect(taskSources({ ...catalog, last: saved })[0]?.models).toEqual(source.models);
  expect(taskSources(catalog, '', saved)[0]?.models).toEqual(source.models);
});

test('reject unavailable levels, but leave an undecided project a way to ask', () => {
  expect(blockedRoute(source, 'writer', 'full')).toBe(true);
  expect(blockedRoute({ ...source, available: false, reason: 'ai_local_only' }, 'writer', 'auto')).toBe(true);
  expect(blockedRoute({ ...source, available: false, reason: 'agent_consent_needed' }, 'writer', 'auto')).toBe(false);
  expect(blockedRoute({ ...source, reason: 'ai_consent_needed' }, ' ', 'auto')).toBe(true);
  const tried = (result: 'no' | 'unavailable' | 'unsupported') => ({
    ...source, models: [{ ...source.models[0]!, trial: { result, context, warnings: [] } }],
  });
  expect(unavailableModel(tried('no'), 'writer')).toBe(false);
  expect(blockedRoute(tried('no'), 'writer', 'auto')).toBe(true);
  expect(blockedRoute(tried('no'), 'writer', 'auto', false, { result: 'yes', context, warnings: [] })).toBe(false);
  expect(blockedRoute(tried('unsupported'), 'writer', 'auto')).toBe(true);
  expect(blockedRoute(tried('unavailable'), 'writer', 'auto')).toBe(false);
  expect(canAdopt({ result: 'nothing_done' })).toBe(false);
  expect(canAdopt({ result: null })).toBe(true);
});

test('task costs keep an unknown bill distinct from a free model', () => {
  const money = (cost: number) => `USD ${cost}`;
  const t = (key: string) => translate('en', key);
  const bill = { requests: 2, cost: 0, incomplete: false };
  const summary: TaskSummary = { id: '1', agent: 'codex', title: 'work', state: 'ready', branch: null,
    updated_at: '', route, payer: 'metered', bill: { ...bill, cost: 17 } };
  expect(taskCost(summary, t, money)).toBe('USD 17');
  // A later local turn can miss its token count without changing earlier charges.
  expect(taskCost({ ...summary, payer: 'local', bill: { ...bill, cost: 17, incomplete: true } }, t, money)).toBe('USD 17');
  expect(taskCost({ ...summary, bill: { ...bill, cost: null } }, t, money)).toBe('Cost unknown');
  expect(taskCost({ route, payer: 'metered' }, t, money)).toBe('Cost unknown');
  expect(taskCost({ route, payer: 'local' }, t, money)).toBe('Free to use');
  expect(taskCost({ route, payer: 'metered', bill: { ...bill, incomplete: true } }, t, money)).toBe('Cost unknown');
  expect(taskCost({ route, payer: 'metered', bill }, t, money)).toBe('USD 0');
  expect(taskCost({ route, payer: 'unknown', bill }, t, money)).toBe('Cost unknown');
  expect(taskCost({ route, payer: 'local', bill: { ...bill, cost: 5 } }, t, money)).toBe('USD 5');
});

test('the trial uses the receipt from the confirmation and omits project content', async () => {
  const post = vi.spyOn(api, 'post').mockResolvedValue({ result: 'yes', context, warnings: [] });
  try {
    const { signal } = new AbortController();
    await tryTools(preview, signal);
    expect(post).toHaveBeenCalledWith('/agents/tries', { ...route, seen_route: 'shown' }, undefined, signal);
  } finally {
    post.mockRestore();
  }
});

test('reviewing the cost and context replaces inherited subscription choices', () => {
  const t = (key: string, values?: Record<string, number | string>) => translate('zh-CN', key, values);
  expect(routeWarnings(preview, t)).toEqual(['提供商按用量收费', '会先试用工具，收取少量费用', expect.stringContaining('8192')]);
  expect(routeWarnings(preview, t, false)).toEqual(['提供商按用量收费', '会先试用工具，收取少量费用']);
  expect(routeWarnings({ ...preview, payer: 'local', warnings: [], will_try: false }, t)).toEqual(['本地模型不收费']);
  expect(routeWarnings({ ...preview, payer: 'unknown', warnings: [] }, t)).toEqual(['这个模型可能收费', '会先试用工具，收取少量费用']);
  const wish: NewTask = { agent: 'claude', permission: 'auto', tree: true, push: false, check: null, card: null,
    text: 'do this', model: null, seen_model: { model: 'opus', effort: 'high' } };
  expect(routedWish(wish, preview)).toEqual({ ...wish, agent: 'codex', route, seen_route: 'shown', seen_model: null });
});

test('a saved loopback model can be rechecked before it runs in a local-only project', () => {
  const loopback: TaskSource = { ...source, local: true, this_computer: true, models: [
    { ...source.models[0]!, reason: 'ai_local_only', available: false, payer: 'unknown' },
    { ...source.models[0]!, model: 'writer-cloud', reason: 'ai_local_only', available: false, payer: 'metered' },
  ] };
  expect(needsLocalCheck(loopback, 'writer')).toBe(true);
  expect(blockedRoute(loopback, 'writer', 'auto')).toBe(true);
  expect(blockedRoute(loopback, 'writer', 'auto', true)).toBe(false);
  expect(blockedRoute(loopback, 'writer-cloud', 'auto', true)).toBe(true);
});
