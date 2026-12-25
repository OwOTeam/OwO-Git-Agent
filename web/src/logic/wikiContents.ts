import { useEffect, useMemo, useState } from 'react';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import type { TreeLine } from '../lib/treeKeys';
import { contentsOf, readContents, type Entry } from '../lib/wikiContents';
import { useWikiPart, type WikiState } from './wiki';

export interface ContentsRow extends TreeLine {
  id: string;
  title: string;
  /** A page of this wiki. */
  page: string | null;
  /** A page that is still to be written, by the name it was asked for. */
  missing: string | null;
  /** Another file of the project, by its path. */
  file: string | null;
  /** The project has no such file. */
  gone: boolean;
  /** A heading in it. */
  anchor: string;
  /** Something on the web. */
  url: string | null;
  changed: boolean;
  /** Folded, with the open page or a changed one in it. */
  holds: boolean;
}

interface Node extends Omit<ContentsRow, 'depth' | 'open' | 'holds'> {
  shut: boolean;
  children: Node[];
}

const FOLDS_KEY = 'owo-wiki-folds:';

/** What somebody folded or unfolded. The key must stay the same for one component. */
function useFolds(key: string) {
  const [folds, setFolds] = useState(() => JSON.parse(localStorage.getItem(FOLDS_KEY + key) ?? '{}') as Record<string, boolean>);
  const change = (more: Record<string, boolean>) => {
    const next = { ...folds, ...more };
    localStorage.setItem(FOLDS_KEY + key, JSON.stringify(next));
    setFolds(next);
  };
  return { folds, change };
}

/** The way through a wiki: what its authors listed, then everything else. */
export function useContents(project: Project, state: WikiState) {
  const { t } = useI18n();
  const written = useWikiPart(project, state, state.sidebar?.format === 'markdown' ? state.sidebar : undefined);
  const { folds, change } = useFolds(`${project.id}:${state.place}`);
  const { pages, sidebar, footer } = state;
  const current = state.creating === null ? state.page?.path : undefined;
  const data = state.wiki.data;

  const find = state.link(sidebar?.path ?? '');
  const nodes = useMemo(() => {
    const byHand = written.data ? readContents(written.data) : null;
    const seen = new Set<string>();
    const node = (above: string, entry: Entry, at: number, all: Entry[]): Node => {
      const again = all.slice(0, at).filter((other) => other.title === entry.title).length;
      const id = `${above}/${entry.title}${again ? `#${again}` : ''}`;
      const link = entry.address === null ? null : find(entry.address);
      const page = entry.page ?? link?.page ?? null;
      if (page) seen.add(page);
      return {
        id,
        title: entry.title,
        page,
        missing: link && link.page === null && link.file === undefined ? link.name : null,
        file: link?.file ?? null,
        gone: link?.gone ?? false,
        anchor: link?.anchor ?? '',
        url: !link && entry.address && /^https?:/i.test(entry.address) ? entry.address : null,
        changed: false,
        folder: entry.children.length > 0,
        shut: false,
        children: entry.children.map((child, index) => node(id, child, index, entry.children)),
      };
    };
    const top = (byHand ?? contentsOf(pages)).map((entry, at, all) => node('', entry, at, all));
    const rest: Entry[] = [
      ...pages.filter((page) => !seen.has(page.path)).map((page) => ({ title: page.title, page: page.path })),
      ...[sidebar, footer].filter((page) => page !== undefined).map((page) => ({ title: t(`wiki.${page.kind}`), page: page.path })),
    ].map((entry) => ({ ...entry, address: null, children: [] }));
    if (rest.length) {
      const others = { title: t('wiki.others'), address: null, children: rest };
      // The place of what is not in the contents never changes with the language.
      top.push({ ...node('', others, 0, [others]), id: '/*', shut: true });
    }
    return top;
  }, [written.data, data, find, t]);

  const isOpen = (node: Node) => folds[node.id] ?? !node.shut;
  const rows = useMemo(() => {
    const flat: ContentsRow[] = [];
    const matters = (node: Node): boolean =>
      node.children.some((child) => (child.page !== null && (child.page === current || state.isChanged(child.page))) || matters(child));
    const walk = (level: Node[], depth: number) => {
      for (const node of level) {
        const open = node.folder && isOpen(node);
        const changed = node.page !== null && Boolean(state.isChanged(node.page));
        flat.push({ ...node, depth, open, changed, holds: node.folder && !open && matters(node) });
        if (open) walk(node.children, depth + 1);
      }
    };
    walk(nodes, 0);
    return flat;
  }, [nodes, folds, current, data]);

  // Whoever comes to a page through a link sees where it is.
  useEffect(() => {
    if (!current) return;
    const way = (level: Node[]): Node[] | null => {
      for (const node of level) {
        if (node.page === current) return [];
        const below = way(node.children);
        if (below) return [node, ...below];
      }
      return null;
    };
    const shut = (way(nodes) ?? []).filter((node) => !isOpen(node));
    if (shut.length) change(Object.fromEntries(shut.map((node) => [node.id, true])));
  }, [current, nodes]);

  return {
    rows,
    current,
    loading: written.loading && Boolean(sidebar),
    toggle: (row: ContentsRow) => change({ [row.id]: !row.open }),
  };
}
