import type { Submodule } from '../api/submodules';
import type { Tree } from '../api/trees';
import type { Project, Status, Summary } from '../api/types';
import { canOpen } from '../lib/submodules';

interface Place {
  project: Project;
  /** Null means detached. Undefined means the state could not be read. */
  branch: string | null | undefined;
  head?: string | null;
  parent?: Project;
  kind?: 'worktree' | 'module';
  /** Only a module not yet listed has to be opened through its parent. */
  add?: string;
}

type Family = {
  of: (project: Project) => Tree[];
  around: (project: Project) => Project | undefined;
};

export type Parts = { parent: Project; modules: Submodule[] }[];

/** Search copies only. Include branches, short IDs and the name of the owning project. */
export function switchPlaces(
  projects: Project[],
  family: Family,
  summaryOf: (id: string) => Summary | undefined,
  parts: Parts,
  checked: ReadonlyMap<string, Pick<Status, 'branch' | 'head'>> = new Map(),
) {
  const places = new Map<string, Place>();
  const include = (place: Place) => {
    const { project, branch, head, parent } = place;
    const group = [project.group, parent?.name, branch, head?.slice(0, 8)].filter(Boolean).join(' ');
    places.set(project.id, { ...place, project: { ...project, group } });
  };
  for (const project of projects) {
    const summary = summaryOf(project.id);
    const parent = family.around(project);
    include({
      project,
      parent,
      kind: parent ? 'module' : undefined,
      branch: summary?.error ? undefined : summary?.branch,
      head: summary?.head,
    });
    for (const tree of family.of(project)) {
      const state = checked.get(tree.project.id);
      include({
        project: tree.project,
        branch: tree.branch ?? state?.branch,
        head: state?.head,
        parent: project,
        kind: 'worktree',
      });
    }
  }

  // Listed modules keep their own name, project ID, logo and permissions.
  const paths = new Set(projects.map(({ path }) => path.replaceAll('\\', '/')));
  for (const { parent, modules } of parts) {
    modules.forEach((one, index) => {
      const path = parent.path.replaceAll('\\', '/') + '/' + one.path;
      if (!canOpen(one) || paths.has(path)) return;
      const project = { ...parent, id: `part-${parent.id}-${index}`, name: one.path, path };
      include({ project, branch: one.branch, head: one.open, parent, kind: 'module', add: one.path });
    });
  }
  return places;
}
