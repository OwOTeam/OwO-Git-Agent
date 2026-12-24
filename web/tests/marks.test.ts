import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';
import type { Signature, Skill } from '../src/api/types';
import de from '../src/i18n/de.json';
import { fileIcon, ICONS } from '../src/lib/fileIcon';
import { markOf } from '../src/lib/signature';
import { groupSkills } from '../src/lib/skills';

const signature = (state: Signature['state']): Signature => ({ id: 'a', kind: 'open_pgp', state, signer: null, key: null });
const verdict = (verified: boolean, reason: string) => ({ id: 'a', verified, reason });

test('the label is green only for a good signature that GitHub does not doubt', () => {
  expect(markOf(signature('good')).tone).toBe('verified');
  expect(markOf(signature('unknown'), verdict(true, 'valid')).tone).toBe('verified');
  expect(markOf(signature('good'), verdict(false, 'unknown_key')).tone).toBe('warning');
  expect(markOf(signature('bad'), verdict(true, 'valid')).tone).toBe('problem');
  expect(markOf(signature('unknown')).tone).toBe('warning');
  expect(markOf(signature('unsigned')).tone).toBe('none');
});

test('every label and reason has a text', () => {
  const marks = (['unsigned', 'good', 'expired', 'revoked', 'bad', 'unknown'] as const).flatMap((state) => [
    markOf(signature(state)),
    markOf(signature(state), verdict(true, 'valid')),
    ...['unknown_key', 'no_user', 'unverified_email', 'bad_email', 'expired_key', 'gpgverify_error'].map((reason) =>
      markOf(signature(state), verdict(false, reason)),
    ),
  ]);
  for (const mark of marks) {
    expect(de).toHaveProperty([mark.label]);
    expect(de).toHaveProperty([mark.reason]);
  }
});

test('files get the icon of their language', () => {
  expect(fileIcon('crates/app/src/main.rs')).toBe('rust');
  expect(fileIcon('web/App.TSX')).toBe('react_ts');
  expect(fileIcon('go.mod')).toBe('go');
  expect(fileIcon('deploy/Dockerfile.prod')).toBe('docker');
  expect(fileIcon('a/b')).toBe('file');
  expect(fileIcon('constructor')).toBe('file');
});

test('every icon is in the package', () => {
  const folder = join(import.meta.dirname, '../node_modules/material-icon-theme/icons');
  expect(ICONS.filter((icon) => !existsSync(join(folder, `${icon}.svg`)))).toEqual([]);
});

test('a skill that several agents share is one row', () => {
  const skill = (agent: string, folder: string, place: Skill['place'], description = 'x') =>
    ({ id: agent + folder + place, agent, folder, name: folder, place, description, author: 'Ann', source: null }) as Skill;
  const skills = [
    skill('claude', 'b', 'user'),
    skill('codex', 'b', 'user'),
    skill('grok', 'b', 'user', 'other content'),
    skill('claude', 'a', 'user'),
    skill('claude', 'z', 'project'),
  ];
  expect(groupSkills(skills).map((group) => [group.name, group.members.length])).toEqual([
    ['z', 1],
    ['a', 1],
    ['b', 2],
    ['b', 1],
  ]);
  expect(groupSkills(skills, 'ann other').map((group) => group.name)).toEqual(['b']);
});
