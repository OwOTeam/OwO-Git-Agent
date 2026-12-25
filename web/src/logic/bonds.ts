import { FileText, GitBranch, GitMerge, NotebookPen, type LucideIcon } from 'lucide-react';
import type { WorkActor, WorkBond } from '../api/types';
import { useI18n } from '../i18n';
import { isSame, type ActorId } from '../lib/actors';
import { otherOf } from '../lib/bonds';
import type { BoardState } from './board';
import { cardTitle, talkName } from './cardWords';

/** Files that are named. The others are counted. */
const NAMED = 3;

export interface Tie {
  bond: WorkBond;
  other: WorkActor;
}

/** What connects a conversation with others: those that it clashes with come first. */
export const tiesOf = (bonds: WorkBond[], actors: WorkActor[], id: ActorId): Tie[] =>
  bonds.flatMap((bond) => {
    const end = otherOf(bond, id);
    const other = end && actors.find((actor) => isSame(actor, end));
    return other ? [{ bond, other }] : [];
  });

const nameOf = (path: string) => path.split('/').at(-1)!;

/** One sentence about two conversations that get in each other's way. */
export function useClashWords() {
  const { t } = useI18n();
  return ({ bond, other }: Tie) => {
    const title = talkName(other, t);
    const [first, ...more] = bond.files;
    if (!first) return t('talks.clash_branch', { title, branch: bond.branch ?? '' });
    return more.length ? t('talks.clash_files', { title, file: nameOf(first), count: more.length + 1 }) : t('talks.clash_file', { title, file: nameOf(first) });
  };
}

export interface Reason {
  icon: LucideIcon;
  text: string;
}

/** Why a program thinks that two conversations have something to do with each other. */
export function useReasons(state: BoardState) {
  const { t, language } = useI18n();
  const list = new Intl.ListFormat(language);
  const files = (paths: string[]) => {
    const rest = paths.length - NAMED;
    return list.format(rest > 0 ? [...paths.slice(0, NAMED), t('talks.bond_more', { count: rest })] : paths);
  };
  return ({ files: together, apart, branch, cards }: WorkBond): Reason[] => {
    const known = state.board?.cards ?? [];
    const shared = cards.flatMap((id) => known.filter((card) => card.id === id));
    return [
      ...(together.length ? [{ icon: FileText, text: t('talks.bond_files', { files: files(together) }) }] : []),
      ...(apart.length ? [{ icon: GitMerge, text: t('talks.bond_apart', { files: files(apart) }) }] : []),
      ...(branch ? [{ icon: GitBranch, text: t('talks.bond_branch', { branch }) }] : []),
      ...shared.map((card) => ({ icon: NotebookPen, text: t('talks.bond_card', { title: cardTitle(card, t) }) })),
    ];
  };
}
