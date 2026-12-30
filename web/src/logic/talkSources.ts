import { useState } from 'react';
import { api } from '../api/client';
import type { Agent, Settings, TalkSource } from '../api/types';
import { useI18n } from '../i18n';
import { announceTalks } from '../lib/changed';
import { useResource } from '../lib/useResource';
import { AGENTS } from './agents';
import { useShell } from './shell';
import { useTools } from './tools';

const SETTING = { claude: 'read_claude', codex: 'read_codex' } as const satisfies Record<Agent, keyof Settings>;

export const mayRead = (settings: Settings, agent: Agent) => settings[SETTING[agent]] === true;

/**
 * Whose conversations may be read. Nobody's until the user agrees, and the
 * answer holds for all projects.
 */
export function useTalkSources(enabled = true) {
  const { t } = useI18n();
  const { settings, saveSettings, notify } = useShell();
  const tools = useTools();
  const sources = useResource(enabled ? 'talk-sources' : null, () => api.get<TalkSource[]>('/talk-sources'));
  const found = (sources.data ?? []).filter((source) => source.found);
  const answered = settings.read_claude !== null || settings.read_codex !== null;
  const decide = async (answers: Partial<Record<Agent, boolean>>, asked: boolean) => {
    const change: Partial<Settings> = {};
    for (const [agent, answer] of Object.entries(answers)) change[SETTING[agent as Agent]] = answer;
    if (!await saveSettings(change)) return false;
    // Only now does the service know, too.
    announceTalks(asked);
    return true;
  };
  return {
    sources,
    found,
    allowed: (agent: Agent) => mayRead(settings, agent),
    /** Agents that are read at the moment. */
    read: found.filter((source) => mayRead(settings, source.agent)).map((source) => source.agent),
    /** Nobody has answered yet, and there is something to ask about. */
    undecided: !answered && found.length > 0,
    /** Not known yet whether there is something to ask about. */
    unknown: !answered && !sources.data && !sources.error,
    decide,
    /** From the settings, one at a time. */
    change: async (agent: Agent, allow: boolean) => {
      if (!await decide({ [agent]: allow }, false)) return;
      notify({ tone: 'ok', replace: `sources:${agent}`, title: t(allow ? 'sources.allowed' : 'sources.stopped', { names: AGENTS[agent] }) });
    },
    /** Opens the question, wherever the user is. */
    ask: () => tools.open({ kind: 'consent' }),
  };
}

export type TalkSources = ReturnType<typeof useTalkSources>;

/** The question. Whoever is found is chosen at the start, but only the button allows it. */
export function useTalkQuestion({ found, decide }: TalkSources) {
  const { close } = useTools();
  const [left, setLeft] = useState<Agent[]>([]);
  const [saving, setSaving] = useState(false);
  return {
    chosen: (agent: Agent) => !left.includes(agent),
    toggle: (agent: Agent) =>
      setLeft(left.includes(agent) ? left.filter((other) => other !== agent) : [...left, agent]),
    none: left.length === found.length,
    saving,
    answer: async (allow: boolean) => {
      setSaving(true);
      const saved = await decide(Object.fromEntries(found.map(({ agent }) => [agent, allow && !left.includes(agent)])), true);
      if (saved) close();
      else setSaving(false);
    },
  };
}
