import { useState } from 'react';
import { api } from '../api/client';
import type { Agent, Settings, TalkSource } from '../api/types';
import { useResource } from '../lib/useResource';
import { useShell } from './shell';

const SETTING = { claude: 'read_claude', codex: 'read_codex' } as const satisfies Record<Agent, keyof Settings>;

/** Whose conversations may be read for the board. The user decides for each. */
export function useTalkSources() {
  const { settings, saveSettings } = useShell();
  const sources = useResource('talk-sources', () => api.get<TalkSource[]>('/talk-sources'));
  const found = (sources.data ?? []).filter((source) => source.found);
  const allowed = (agent: Agent) => settings[SETTING[agent]];
  return {
    sources,
    found,
    allowed,
    /** Agents that are read at the moment. */
    read: found.filter((source) => allowed(source.agent)).map((source) => source.agent),
    /** Somebody has to decide before anything is read. */
    undecided: found.length > 0 && found.every((source) => allowed(source.agent) === null),
    decide: (answers: Partial<Record<Agent, boolean>>) => {
      const change: Partial<Settings> = {};
      for (const [agent, answer] of Object.entries(answers)) change[SETTING[agent as Agent]] = answer;
      return saveSettings(change);
    },
  };
}

export type TalkSources = ReturnType<typeof useTalkSources>;

/** The question on the board, with everything chosen at the start. */
export function useTalkQuestion({ found, decide }: TalkSources) {
  const [left, setLeft] = useState<Agent[]>([]);
  const answer = (allow: boolean) =>
    decide(Object.fromEntries(found.map(({ agent }) => [agent, allow && !left.includes(agent)])));
  return {
    chosen: (agent: Agent) => !left.includes(agent),
    toggle: (agent: Agent) =>
      setLeft(left.includes(agent) ? left.filter((other) => other !== agent) : [...left, agent]),
    none: left.length === found.length,
    answer,
  };
}
