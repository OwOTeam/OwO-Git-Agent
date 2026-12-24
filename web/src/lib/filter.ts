import type { Project } from '../api/types';

/** Every word has to occur in the name, group or path. */
export function filterProjects(projects: Project[], query: string): Project[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return projects;
  const hits = projects.filter((project) => {
    const text = `${project.name} ${project.group} ${project.path}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
  // A hit in the name is what was meant more often than one in the path.
  const inName = (project: Project) => project.name.toLowerCase().includes(words[0]!);
  return [...hits.filter(inName), ...hits.filter((project) => !inName(project))];
}

export interface Group {
  name: string;
  projects: Project[];
}

/** Pinned projects first, then groups and names in alphabetical order. */
export function groupProjects(projects: Project[], language: string): { pinned: Project[]; groups: Group[] } {
  const compare = new Intl.Collator(language, { numeric: true, sensitivity: 'base' }).compare;
  const sorted = [...projects].sort((a, b) => compare(a.name, b.name));
  const groups = new Map<string, Project[]>();
  for (const project of sorted.filter((project) => !project.pinned)) {
    groups.set(project.group, [...(groups.get(project.group) ?? []), project]);
  }
  return {
    pinned: sorted.filter((project) => project.pinned),
    groups: [...groups]
      .map(([name, projects]) => ({ name, projects }))
      .sort((a, b) => compare(a.name, b.name)),
  };
}
