import { expect, test } from 'vitest';
import type { AgentOffers } from '../api/agentModels';
import { effortsOf, inherited, isAsChosen, modelText, NO_MODEL } from './agentModels';

const offers: AgentOffers = {
  agent: 'claude',
  installed: true,
  models: [
    { model: 'opus', name: 'Opus', means: 'claude-opus-5-6', efforts: ['low', 'max'], effort: null },
    { model: 'old', name: 'Old', means: null, efforts: [], effort: null },
  ],
  own: { model: 'claude-opus-5-6', effort: 'low' },
  error: null,
};

test('the nearest level counts, for both parts together', () => {
  const [mine, usual] = [{ model: 'a', effort: null }, { model: 'b', effort: 'high' }];
  const none = { claude: null, codex: null };
  expect(inherited('claude', { ...none, claude: mine }, { ...none, claude: usual })).toEqual({ model: mine, level: 'project' });
  expect(inherited('claude', none, { ...none, claude: usual }).level).toBe('settings');
  expect(inherited('codex', none, { ...none, claude: usual })).toEqual({ model: NO_MODEL, level: 'agent' });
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
