import Ajv from 'ajv/dist/2020.js';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';
import type { DiscardRequest, DiscardedWithUndo, UndoResult } from '../src/api/discard';
import type { Plan, StepRequest } from '../src/api/forecast';

// The browser client checks real responses. Check the request shapes as well.
const contract = JSON.parse(readFileSync(join(import.meta.dirname, '../../docs/api/openapi.json'), 'utf8'));
const ajv = new Ajv({ strict: false });
const validate = (name: string, reply = false) => {
  const post = contract.paths[`/projects/{id}/${name}`].post;
  const body = reply ? post.responses['200'] : post.requestBody;
  return ajv.compile({ components: contract.components, ...body.content['application/json'].schema });
};

test('a continuation passes back the resolutions as seen and sends approvals only on execution', () => {
  const forecast = validate('forecast');
  const operation = validate('operation');
  const decision = { stage: false, pending: { paths: ['greeting.txt'], version: 'v1' } };
  const step = { step: 'continue', message: 'merge: combined', decision } as const;
  expect(forecast({ does: 'step', ...step, decision: null } satisfies Plan)).toBe(true);
  expect(forecast({ does: 'step', ...step } satisfies Plan)).toBe(true);
  expect(operation({ ...step, accepted: ['seen'] } satisfies StepRequest)).toBe(true);
  expect(forecast({ does: 'step', ...step, accepted: [] })).toBe(false);
  expect(operation({ ...step, decision: { stage: true, pending: { paths: [] } } })).toBe(false);
});

test('discard returns both undo identifiers together and a separate reply for overlaps', () => {
  const discard = validate('discard');
  const reply = validate('discard', true);
  const files = { tracked: ['greeting.txt'], untracked: [] };
  const ids = { backup: 'saved', trash: null };
  const old = { moved_to: null, submodules: [] };
  expect(discard({ ...files, with_undo: true } satisfies DiscardRequest)).toBe(true);
  expect(discard({ ...files, undo: { ...ids, apply: false } } satisfies DiscardRequest)).toBe(true);
  expect(discard({ ...files, undo: { trash: 'name' } })).toBe(false);
  expect(reply(old)).toBe(true);
  expect(reply({ ...old, ...ids } satisfies DiscardedWithUndo)).toBe(true);
  expect(reply({ ...old, backup: 'saved' })).toBe(false);
  expect(reply({ blocked: files.tracked } satisfies UndoResult)).toBe(true);
  expect(reply({ ...old, blocked: [] })).toBe(false);
});
