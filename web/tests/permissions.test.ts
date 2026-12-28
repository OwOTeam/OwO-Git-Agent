import { describe, expect, it } from 'vitest';
import type { Sharing } from '../src/api/requests';
import type { AgentPolicy, AiPolicy, Project } from '../src/api/types';
import { byPermission, needsPermission, sharingChoice } from '../src/lib/permissions';

const project = (name: string, cloud: AiPolicy, tasks: AgentPolicy = 'ask') =>
  ({ id: name, name, ai_policy: cloud, agent_policy: tasks, path: `/shop/${name}` }) as Project;

describe('project permissions', () => {
  const local = project('Archive', 'local_only');
  const open = project('Shop', 'allow', 'allow');
  const tasks = project('Garden', 'allow');
  const first = project('Shop 2', 'ask', 'allow');
  const next = project('Shop 10', 'ask');
  const all = [local, open, tasks, next, first];

  it('puts the cloud questions first, then tasks that can actually be given', () => {
    expect(byPermission(all, '', 'en')).toEqual([first, next, tasks, local, open]);
    // The order of the sidebar does not change.
    expect(all).toEqual([local, open, tasks, next, first]);
  });

  it('searches names without case or surrounding spaces, leaving out matches in paths', () => {
    expect(byPermission(all, ' sHoP ', 'de')).toEqual([first, next, open]);
    expect(byPermission(all, 'missing', 'zh-CN')).toEqual([]);
  });

  it('offers the permissions page only where that setting helps', () => {
    expect(['ai_consent_needed', 'ai_local_only', 'agent_consent_needed', 'talk_consent_needed'].every(needsPermission)).toBe(true);
    expect([null, 'agents_paused', 'agent_stopped', 'unknown_project', 'ai_key_missing', 'talk_read_off'].some(needsPermission)).toBe(false);
  });

  it('can revoke temporary access without enabling sharing first', () => {
    const sharing: Sharing = { all: 'first', projects: { [tasks.id]: 'each' }, active: [open.id] };
    expect(sharingChoice(open, sharing)).toEqual({ value: 'default', disabled: false, canStop: true });
    expect(sharingChoice(first, sharing)).toEqual({ value: 'default', disabled: false, canStop: false });
    expect(sharingChoice(tasks, sharing)).toEqual({ value: 'each', disabled: false, canStop: false });
  });

  it('keeps local projects closed and respects project exceptions to the global default', () => {
    const sharing: Sharing = {
      all: 'ask',
      projects: { [tasks.id]: 'each', [first.id]: 'first', [next.id]: 'read' },
      active: [local.id, open.id, tasks.id, first.id],
    };
    expect(sharingChoice(local, sharing)).toEqual({ value: 'closed', disabled: true, canStop: false });
    expect(sharingChoice(open, sharing)).toEqual({ value: 'default', disabled: false, canStop: false });
    expect(sharingChoice(tasks, sharing)).toEqual({ value: 'each', disabled: false, canStop: true });
    expect(sharingChoice(first, sharing)).toEqual({ value: 'first', disabled: false, canStop: true });
    expect(sharingChoice(next, sharing)).toEqual({ value: 'read', disabled: false, canStop: false });
  });
});
