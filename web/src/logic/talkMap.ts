import { useMemo, useState } from 'react';
import type { WorkActor, WorkBond } from '../api/types';
import { useI18n } from '../i18n';
import { isHelper, type ActorId } from '../lib/actors';
import { keyOf } from '../lib/bonds';
import { sharedOf, type Shared } from '../lib/shared';
import { spread, type Place } from '../lib/spread';
import type { BoardState } from './board';
import { talkName } from './cardWords';
import type { Conversations } from './conversations';

const ARRANGEMENT = 'owo-board-map';
/** With more files than this, nobody finds one. The others are counted. */
const MOST_FILES = 30;

export const ARRANGEMENTS = ['tree', 'shared', 'free'] as const;
export type Arrangement = (typeof ARRANGEMENTS)[number];

interface Line {
  between: [string, string];
  kind: 'known' | 'inferred' | 'clash';
  why?: { label: string; onOpen: () => void };
}

/** The files that connect the most, and how many others there are. */
function fewer(shared: Shared[]): { shared: Shared[]; unshown: number } {
  const files = shared.filter(({ kind }) => kind === 'file');
  const weight = ({ talks, clashing }: Shared) => clashing.length * 100 + talks.length;
  const kept = new Set([...files].sort((one, other) => weight(other) - weight(one)).slice(0, MOST_FILES));
  return { shared: shared.filter((one) => one.kind !== 'file' || kept.has(one)), unshown: files.length - kept.size };
}

/** What a map of the conversations shows, in the arrangement that was chosen last. */
export function useTalkMap(state: BoardState, talks: Conversations) {
  const { t } = useI18n();
  const [arrangement, setArrangement] = useState<Arrangement>(
    () => ARRANGEMENTS.find((one) => one === localStorage.getItem(ARRANGEMENT)) ?? 'tree',
  );
  const [unfolded, setUnfolded] = useState<string[]>([]);
  const [bond, setBond] = useState<WorkBond | null>(null);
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
  const things = useMemo(() => fewer(sharedOf(bonds, cards ?? [], actors)), [actors, bonds, cards]);
  const uses = things.shared.flatMap(({ kind, id, talks: users, clashing }) =>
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
    ...things,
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
