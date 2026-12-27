import { useEffect, useMemo, useState } from 'react';
import { api } from '../api/client';
import type { MarketSkill, MarketSkillDetail, Project, Skill, SkillList } from '../api/types';
import { useI18n } from '../i18n';
import { groupSkills } from '../lib/skills';
import { useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

/** Skills of the agents, for all projects or one. */
export function useSkills() {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const projects = useResource('skill-projects', () => api.get<{ projects: Project[] }>('/projects'));
  /** Empty: all projects. */
  const [place, setPlace] = useState('');
  const [query, setQuery] = useState('');
  const suffix = place ? `?project=${encodeURIComponent(place)}` : '';
  const list = useResource(`skills:${place}`, () => api.get<SkillList>(`/skills${suffix}`));
  const groups = useMemo(() => groupSkills(list.data?.skills ?? [], query), [list.data, query]);
  const agents = list.data?.agents ?? [];
  const agentName = (id: string) => agents.find((agent) => agent.id === id)?.name ?? id;

  return {
    list,
    groups,
    agents: agents.filter((agent) => agent.installed),
    agentName,
    projects: projects.data?.projects ?? [],
    place,
    setPlace,
    query,
    setQuery,
    busy,
    canSwitch: (skill: Skill) => (place ? skill.state.project_switch : skill.state.user_switch),
    /** Why the switch is missing. */
    reason: (skill: Skill) => {
      const agent = agents.find((item) => item.id === skill.agent);
      if (!agent?.user_switch) return t('skills.no_switch', { agent: agentName(skill.agent) });
      if (place && !agent.project_switch) return t('skills.no_project_switch', { agent: agent.name });
      if (place && skill.state.decided_by === 'user') return t('skills.off_everywhere', { agent: agent.name });
      return t('skills.settings_unreadable', { agent: agent.name });
    },
    /** Extra note about what switching this skill writes. */
    note: (skill: Skill) =>
      place && skill.agent === 'antigravity'
        ? t('skills.project_in_git', { agent: agentName(skill.agent), file: '.agents/skills.json' })
        : null,
    toggle: (skill: Skill) =>
      run(skill.id, async () => {
        const enabled = !skill.state.enabled;
        await api.put(`/skill-states${suffix}`, { agent: skill.agent, skill: skill.folder, enabled });
        await list.reload();
      }),
    loadText: (skill: Skill) => api.get<{ text: string; files: string[] }>(`/skills/${skill.id}${suffix}`),
    install: (skill: MarketSkillDetail, chosen: string[]) =>
      run('install', async () => {
        await api.post(`/skill-market/install${suffix}`, { id: skill.id, hash: skill.hash, agents: chosen });
        await list.reload();
        notify({ tone: 'ok', title: t('skills.installed', { skill: skill.name }) });
      }),
  };
}

export type SkillsState = ReturnType<typeof useSkills>;

/** Search in the public registry, a moment after typing stops. */
export function useSkillMarket() {
  const [typed, setTyped] = useState('');
  const [words, setWords] = useState('');
  const [chosen, choose] = useState<string | null>(null);
  useEffect(() => {
    const timer = setTimeout(() => setWords(typed.trim()), 400);
    return () => clearTimeout(timer);
  }, [typed]);
  const active = words.length >= 2;
  const found = useResource(active ? `market:${words}` : null, () =>
    api.get<MarketSkill[]>('/skill-market', { q: words }),
  );
  const detail = useResource(chosen ? `market-skill:${chosen}` : null, () =>
    api.get<MarketSkillDetail>('/skill-market/detail', { id: chosen }),
  );
  return { typed, setTyped, active, found, chosen, choose, detail };
}
