import { useEffect, useState } from 'react';
import type { BranchRules, ProtectedBranches } from '../api/branchRules';
import { api } from '../api/client';
import type { Branch, Project } from '../api/types';
import { useHostingChanged } from '../lib/changed';
import { sameContent, useResource } from '../lib/useResource';
import { askForSection, forgetSection, type HubProps, sectionAskedFor } from './hosting';
import { openTab } from './openTab';

/** Rules seldom change, and each look costs a few requests. */
const EVERY = 300_000;
/** From here on, a list needs a field to search in. */
const MANY = 10;

/** Reasons that are said elsewhere, or that mean there cannot be any protection. */
const QUIET = ['not_on_github', 'github_signed_out', 'github_token_rejected', 'branch_rules_plan'];

/** Which branches are protected, whatever protects them. */
export function useProtectedBranches(project: Project) {
  const load = () => api.get<ProtectedBranches>(`/projects/${project.id}/github/protected-branches`);
  const found = useResource(project.id, load, EVERY, sameContent);
  useHostingChanged(found.reload);
  const { data, error } = found;
  const names = new Set(data?.branches);
  /** What the branch, or the one it is pushed to, is called on GitHub. */
  const nameThere = (branch: Branch): string | null => {
    const start = `${data?.remote}/`;
    const there = branch.remote ? branch.name : branch.upstream_gone ? null : branch.upstream;
    return data && there?.startsWith(start) ? there.slice(start.length) : null;
  };
  return {
    data,
    nameThere,
    /** The same, but only if it is protected. */
    protectedAs: (branch: Branch): string | null => {
      const name = nameThere(branch);
      return name !== null && names.has(name) ? name : null;
    },
    /** Without a mark, a branch would look as if it were free. */
    unknown: !data && error !== undefined && !QUIET.includes(error.code),
    reload: found.reload,
  };
}

/** Shows what GitHub demands of this branch. */
export function showRules(project: Project, branch: string) {
  askForSection({ project: project.id, section: 'rules', of: branch });
  openTab(project, 'github');
}

/** The branches on GitHub, and what is demanded of the chosen one. */
export function useBranchRules({ project, repository }: HubProps) {
  const [chosen, choose] = useState(() => sectionAskedFor(project)?.of ?? repository.default_branch);
  useEffect(() => {
    forgetSection();
  }, []);
  const [filter, setFilter] = useState('');
  const marked = useProtectedBranches(project);
  const branches = useResource(project.id, () => api.get<Branch[]>(`/projects/${project.id}/branches`));
  const load = () => api.get<BranchRules>(`/projects/${project.id}/github/branch-rules`, { branch: chosen });
  const rules = useResource(`${project.id}:${chosen}`, load, EVERY, sameContent);
  const start = `${marked.data?.remote ?? 'origin'}/`;
  const known = (branches.data ?? []).filter((branch) => branch.remote && branch.name.startsWith(start));
  const guarded = marked.data?.branches ?? [];
  const all = [...new Set([repository.default_branch, chosen, ...guarded, ...known.map((branch) => branch.name.slice(start.length))])];
  const wanted = filter.trim().toLowerCase();
  return {
    rules,
    chosen,
    choose,
    shown: all.filter((name) => name.toLowerCase().includes(wanted)),
    /** Further protected branches that are not in the list. */
    more: marked.data?.more ?? false,
    unknown: marked.unknown,
    isProtected: (name: string) => guarded.includes(name),
    searchable: all.length > MANY,
    filter,
    setFilter,
    reload: () => Promise.all([rules.reload(), marked.reload()]).then(() => {}),
  };
}

/** Nothing stands in the way of anything. */
export const isFree = ({ sets, older }: BranchRules) => sets.length === 0 && older.sight === 'none';
