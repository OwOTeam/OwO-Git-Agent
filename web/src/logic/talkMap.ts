import { useMemo, useState } from 'react';
import type { Project, WorkActor, WorkBond } from '../api/types';
import { useI18n } from '../i18n';
import { isHelper, type ActorId } from '../lib/actors';
import { keyOf } from '../lib/bonds';
import { useFolds } from '../lib/folds';
import { sharedOf } from '../lib/shared';
import { endsOf, foldShared, type FolderBox } from '../lib/sharedFolders';
import { spread, type Place } from '../lib/spread';
import type { BoardState } from './board';
import { talkName } from './cardWords';
import type { Conversations } from './conversations';

const ARRANGEMENT = 'owo-board-map';

export const ARRANGEMENTS = ['tree', 'shared', 'free'] as const;
export type Arrangement = (typeof ARRANGEMENTS)[number];

interface Line {
  between: [string, string];
  kind: 'known' | 'inferred' | 'clash';
  why?: { label: string; onOpen: () => void };
}

/** What a map of the conversations shows, in the arrangement that was chosen last. */
export function useTalkMap(project: Project, state: BoardState, talks: Conversations) {
  const { t } = useI18n();
  const [arrangement, setArrangement] = useState<Arrangement>(
    () => ARRANGEMENTS.find((one) => one === localStorage.getItem(ARRANGEMENT)) ?? 'tree',
  );
  const [unfolded, setUnfolded] = useState<string[]>([]);
  const [bond, setBond] = useState<WorkBond | null>(null);
  const { folds, change } = useFolds(`owo-map-folders:${project.id}`);
  /** Whose files are listed in a window: a folder, or everything. */
  const [listed, setListed] = useState<string | null>(null);
  const { actors, bonds, drawn } = talks;
  const cards = state.board?.cards;

  const nameOf = (id: ActorId) => {
    const actor = talks.named(id);
    return actor ? talkName(actor, t) : '';
  };
  const ties = drawn.map((one): Line => {
    const [a, b] = one.between;
    const values = { one: nameOf(a), other: nameOf(b) };
    return {
      between: [keyOf(a), keyOf(b)],
      kind: one.clash ? 'clash' : 'inferred',
      why: { label: t(one.clash ? 'talks.line_clash' : 'talks.line', values), onOpen: () => setBond(one) },
    };
  });
  const conversations = actors.filter((actor) => !isHelper(actor));
  const origins = conversations.flatMap((actor): Line[] => {
    const parent = actor.parent && conversations.find(({ agent, id }) => agent === actor.agent && id === actor.parent!.actor);
    return parent ? [{ between: [keyOf(parent), keyOf(actor)], kind: 'known' }] : [];
  });
  const shared = useMemo(() => sharedOf(bonds, cards ?? [], actors), [actors, bonds, cards]);
  const files = useMemo(() => foldShared(shared.filter(({ kind }) => kind === 'file'), folds), [shared, folds]);
  const others = shared.filter(({ kind }) => kind !== 'file');
  const uses = [...others, ...endsOf(files)].flatMap(({ kind, id, talks: users, clashing }) =>
    users.map((user): Line => ({ between: [user, `${kind} ${id}`], kind: clashing.includes(user) ? 'clash' : 'known' })),
  );
  const lines = { tree: ties, shared: uses, free: [...origins, ...ties] }[arrangement];

  // The same conversations and lines give the same picture, whoever was active last.
  const isFree = arrangement === 'free';
  const pairs = [...origins, ...ties].map(({ between }) => [...between].sort().join('\n')).sort();
  const picture = JSON.stringify(isFree ? [conversations.map(keyOf).sort(), pairs.map((pair) => pair.split('\n'))] : [[], []]);
  const places = useMemo(() => {
    const [keys, links] = JSON.parse(picture) as [string[], [string, string][]];
    const found = spread(keys.length, links.map(([a, b]) => [keys.indexOf(a), keys.indexOf(b)]));
    return new Map(keys.map((key, at) => [key, found[at]!]));
  }, [picture]);

  return {
    talks,
    arrangement,
    arrange: (next: Arrangement) => {
      localStorage.setItem(ARRANGEMENT, next);
      setArrangement(next);
    },
    /** Whose helpers are shown. */
    unfolded,
    fold: (id: string) => setUnfolded((now) => (now.includes(id) ? now.filter((one) => one !== id) : [...now, id])),
    lines,
    /** Tasks and branches that connect conversations. */
    others,
    /** The files that do, in the box of the whole project. */
    files,
    isAnyOpen: files.inside.some((box) => box.kind === 'folder' && box.open),
    toggleFolder: ({ row, open }: FolderBox) => change(Object.fromEntries(row.map((path) => [path, !open]))),
    foldFolders: () => change(Object.fromEntries(Object.keys(folds).map((path) => [path, false]))),
    listed,
    list: setListed,
    places: (isFree ? conversations : []).map((actor): { actor: WorkActor; place: Place } => ({ actor, place: places.get(keyOf(actor))! })),
    /** The line that somebody wants to know more about. */
    bond,
    close: () => setBond(null),
    /** One window after the other, and not one on top of the other. */
    open: (id: ActorId) => {
      setBond(null);
      state.parts.open(id);
    },
  };
}

export type MapState = ReturnType<typeof useTalkMap>;
