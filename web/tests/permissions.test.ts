import { describe, expect, it } from 'vitest';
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
    const sharing = { all: false, projects: [tasks.id], active: [open.id] };
    expect(sharingChoice(open, sharing)).toEqual({ value: 'ask', disabled: false, canStop: true });
    expect(sharingChoice(first, sharing)).toEqual({ value: 'ask', disabled: false, canStop: false });
    expect(sharingChoice(tasks, sharing)).toEqual({ value: 'allow', disabled: false, canStop: false });
  });

  it('keeps local projects closed and individual settings intact under the global switch', () => {
    const sharing = { all: true, projects: [tasks.id], active: [] };
    expect(sharingChoice(local, sharing)).toEqual({ value: '', disabled: true, canStop: false });
    expect(sharingChoice(open, sharing)).toEqual({ value: 'allow', disabled: true, canStop: false });
    expect(sharing.projects).toEqual([tasks.id]);
  });
});
