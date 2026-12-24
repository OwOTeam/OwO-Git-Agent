import type { Skill } from '../api/types';

/** One skill with all agents that have it. */
export interface SkillGroup {
  name: string;
  /** The one whose text is shown. */
  main: Skill;
  members: Skill[];
}

/**
 * Agents often share a skill through links. It is one row then. Skills that
 * have the same name but other content stay apart.
 */
export function groupSkills(skills: Skill[], query = ''): SkillGroup[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const groups = new Map<string, SkillGroup>();
  for (const skill of skills) {
    const text = `${skill.folder} ${skill.name} ${skill.description} ${skill.author ?? ''} ${skill.source ?? ''}`;
    if (!words.every((word) => text.toLowerCase().includes(word))) continue;
    const key = `${skill.place}\n${skill.folder}\n${skill.description}`;
    const group = groups.get(key);
    if (!group) groups.set(key, { name: skill.folder, main: skill, members: [skill] });
    // Several folders of one agent can lead to the same skill.
    else if (!group.members.some((known) => known.agent === skill.agent)) group.members.push(skill);
  }
  const order = { project: 0, user: 1, system: 2 };
  return [...groups.values()].sort(
    (a, b) => order[a.main.place] - order[b.main.place] || a.name.localeCompare(b.name),
  );
}
