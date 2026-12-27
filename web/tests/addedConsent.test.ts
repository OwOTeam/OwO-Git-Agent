import { expect, it } from 'vitest';
import type { AddResult, AiPolicy, Project } from '../src/api/types';
import { firstPolicy, newlyAdded, projectLabels, stillAsking } from '../src/lib/addedConsent';

const project = (id: string, policy: AiPolicy = 'ask'): Project => ({
  id,
  name: id,
  path: id,
  group: '',
  pinned: false,
  ai_policy: policy,
  agent_policy: 'ask',
  logo: { kind: 'auto' },
  wiki: null,
  skill_pack: null,
  chat_model: null,
  check: null,
});

it('counts only successful new projects once, whatever their paths', () => {
  const shop = project('shop');
  const results: AddResult[] = [
    { path: 'old', repo: project('old'), error: null, known: true },
    { path: 'shop', repo: shop, error: null, known: false },
    { path: 'shop/src', repo: shop, error: null, known: false },
    { path: 'missing', repo: null, error: 'folder_missing', known: false },
  ];
  expect(newlyAdded(results)).toEqual([shop]);
});

it('asks about just this batch, leaving out decided projects, worktrees and removed projects', () => {
  const added = [project('a'), project('tree'), project('gone'), project('b'), project('c', 'allow'), project('d')];
  const renamed = { ...project('a'), name: 'shop' };
  const now = [project('other'), renamed, project('b', 'local_only'), project('c'), project('d', 'allow')];
  expect(stillAsking(added, now)).toEqual([renamed]);
});

it('changes only the cloud policy and leaves a later decision alone', () => {
  expect(firstPolicy(project('a'))).toEqual({});
  expect(firstPolicy(project('b'), 'ask')).toEqual({});
  expect(firstPolicy(project('c'), 'local_only')).toEqual({ ai_policy: 'local_only' });
  expect(firstPolicy(project('d'), 'allow')).toEqual({ ai_policy: 'allow' });
  expect(firstPolicy(project('e', 'local_only'), 'allow')).toEqual({});
  expect(firstPolicy(project('f', 'allow'), 'local_only')).toEqual({});
});

it('shows folders only where project names are ambiguous', () => {
  const shop = { ...project('a'), name: 'shop', path: 'old/shop' };
  const other = { ...project('b'), name: 'shop', path: 'new/shop' };
  expect(projectLabels([shop, project('blog'), other])).toEqual([
    { id: 'a', label: 'old/shop' },
    { id: 'blog', label: 'blog' },
    { id: 'b', label: 'new/shop' },
  ]);
});
