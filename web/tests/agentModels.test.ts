import { expect, test } from 'vitest';
import type { AgentModels, AgentOffers } from '../src/api/agentModels';
import { effortsOf, inherited, isAsChosen, lacksName, modelText, modelTitle, NO_MODEL, withModel } from '../src/lib/agentModels';
import { changed } from '../src/lib/newest';

const offers: AgentOffers = {
  agent: 'claude',
  installed: true,
  models: [
    { model: 'opus', name: 'Opus', means: 'claude-opus-5-6', efforts: ['low', 'max'], effort: null },
    { model: 'old', name: 'Old', means: null, efforts: [], effort: null },
  ],
  own: { model: 'claude-opus-5-6', effort: 'low' },
  effort: null,
  error: null,
};

test('the nearest level counts, for both parts together', () => {
  const [mine, usual] = [{ model: 'a', effort: null }, { model: 'b', effort: 'high' }];
  const none = { claude: null, codex: null };
  expect(inherited('claude', { ...none, claude: mine }, { ...none, claude: usual })).toEqual({ model: mine, level: 'project' });
  expect(inherited('claude', none, { ...none, claude: usual }).level).toBe('settings');
  expect(inherited('codex', none, { ...none, claude: usual })).toEqual({ model: NO_MODEL, level: 'agent' });
  // The service leaves them out as long as nobody has decided anything.
  expect(inherited('codex', undefined, undefined)).toEqual({ model: NO_MODEL, level: 'agent' });
});

test('a choice for one agent keeps what another window has decided for the other', () => {
  const [mine, theirs] = [{ model: 'a', effort: null }, { model: 'b', effort: 'high' }];
  // This window has read the settings before the other one saved.
  const newest: { theme: string; agent_models: AgentModels } = { theme: 'dark', agent_models: { claude: null, codex: theirs } };
  const saved = changed(newest, (now) => ({ agent_models: withModel(now.agent_models, 'claude', mine) }));
  expect(saved).toEqual({ theme: 'dark', agent_models: { claude: mine, codex: theirs } });
  expect(changed(newest, { theme: 'light' })).toEqual({ ...newest, theme: 'light' });
  expect(withModel(undefined, 'codex', mine)).toEqual({ claude: null, codex: mine });
});

test('a name that nobody has typed is not a choice', () => {
  expect(lacksName({ model: '', effort: null })).toBe(true);
  expect([lacksName(null), lacksName(NO_MODEL), lacksName({ model: 'a', effort: null })]).toEqual([false, false, false]);
  expect(effortsOf('claude', offers, { model: '', effort: null })).toEqual({ efforts: ['low', 'medium', 'high', 'xhigh', 'max'], usual: null });
});

test('a level in the settings of the agent counts for every model', () => {
  const set = { ...offers, effort: 'max', own: { model: 'claude-opus-5-6', effort: 'max' } };
  for (const model of ['opus', 'x', null]) expect(effortsOf('claude', set, { model, effort: null }).usual).toBe('max');
});

test('the levels are those of the model that will work', () => {
  expect(effortsOf('claude', offers, { model: 'opus', effort: null })).toEqual({ efforts: ['low', 'max'], usual: null });
  // Without a choice it is the one of the agent, under its full name.
  expect(effortsOf('claude', offers, NO_MODEL)).toEqual({ efforts: ['low', 'max'], usual: 'low' });
  expect(effortsOf('claude', offers, { model: 'old', effort: null }).efforts).toEqual([]);
  // A typed name, or no list at all.
  expect(effortsOf('claude', offers, { model: 'x', effort: null }).efforts).toHaveLength(5);
  expect(effortsOf('codex', undefined, NO_MODEL).efforts).toHaveLength(4);
});

test('says when another model works', () => {
  expect(isAsChosen('opus[1m]', 'claude-opus-5-6')).toBe(true);
  expect(isAsChosen('opus', 'claude-sonnet-5-6')).toBe(false);
  expect(isAsChosen('gpt-5.5', 'gpt-5.5-mini-x')).toBe(true);
  expect(isAsChosen('gpt-5.5-mini', 'gpt-5.5')).toBe(false);
  // Nobody can tell what these stand for.
  expect(isAsChosen('best', 'claude-opus-5-6')).toBe(true);
  expect(isAsChosen(null, 'test')).toBe(true);
  expect(modelText({ model: 'opus', effort: 'high' })).toBe('opus · high');
});

test('a model has the name from the list, also behind its full name', () => {
  expect(modelTitle(offers, { model: 'claude-opus-5-6', effort: 'high' })).toBe('Opus · high');
  expect(modelTitle(offers, { model: 'x', effort: null })).toBe('x');
  expect(modelTitle(undefined, { model: 'opus', effort: null })).toBe('opus');
  expect(modelTitle(offers, NO_MODEL)).toBe('');
});
