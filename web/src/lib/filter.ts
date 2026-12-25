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

export interface Sorted {
  pinned: Project[];
  groups: Group[];
  /** How far below another project it is. Missing if it stands for itself. */
  depth: Map<string, number>;
}

/**
 * Pinned projects first, then groups and names in alphabetical order. What is
 * part of another project comes right below that one, wherever that is. While
 * searching, the other one can be missing. Then it stands for itself.
 */
export function groupProjects(
  projects: Project[],
  language: string,
  partOf: (project: Project) => string | undefined = () => undefined,
): Sorted {
  const compare = new Intl.Collator(language, { numeric: true, sensitivity: 'base' }).compare;
  const sorted = [...projects].sort((a, b) => compare(a.name, b.name));
  const shown = new Set(projects.map((project) => project.id));
  const above = (project: Project) => {
    const id = partOf(project);
    return id !== undefined && shown.has(id) ? id : undefined;
  };
  const depth = new Map<string, number>();
  const withParts = (project: Project, level: number): Project[] => {
    if (level) depth.set(project.id, level);
    const parts = sorted.filter((one) => above(one) === project.id);
    return [project, ...parts.flatMap((part) => withParts(part, level + 1))];
  };
  const tops = sorted.filter((project) => above(project) === undefined);
  const groups = new Map<string, Project[]>();
  for (const project of tops.filter((project) => !project.pinned)) {
    groups.set(project.group, [...(groups.get(project.group) ?? []), ...withParts(project, 0)]);
  }
  return {
    depth,
    pinned: tops.filter((project) => project.pinned).flatMap((project) => withParts(project, 0)),
    groups: [...groups]
      .map(([name, projects]) => ({ name, projects }))
      .sort((a, b) => compare(a.name, b.name)),
  };
}
