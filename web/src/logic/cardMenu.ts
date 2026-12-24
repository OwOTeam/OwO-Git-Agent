import { Archive, BookOpen, MessageSquare, SquareArrowRight, Trash2 } from 'lucide-react';
import type { Card, Project } from '../api/types';
import { useI18n } from '../i18n';
import type { MenuEntry } from '../lib/menu';
import { AGENTS } from './agents';
import { STAGES, type BoardState } from './board';
import { useOpenTalk } from './talk';

/** A card can come from many conversations. The latest are the useful ones. */
const TALKS = 3;

export function useCardMenu(project: Project, state: BoardState) {
  const { t } = useI18n();
  const talk = useOpenTalk(project);
  return (card: Card): MenuEntry[] => {
    const talks = [...new Map(card.sources.map((source) => [source.talk, source])).values()].slice(0, TALKS);
    return [
      { label: t('board.open'), icon: BookOpen, run: () => state.open(card.id) },
      null,
      ...talks.map((source) => ({
        label: t('talk.go_on_with', { title: source.title || t('board.untitled') }),
        icon: MessageSquare,
        hint: AGENTS[source.agent],
        run: () => void talk.open(source),
      })),
      null,
      ...STAGES.filter((stage) => stage !== card.stage).map((stage) => ({
        label: t('board.move_to', { stage: t(`board.stage_${stage}`) }),
        icon: SquareArrowRight,
        run: () => state.move(card.id, stage),
      })),
      null,
      ...(card.stage === 'dropped' || card.origin === 'manual'
        ? []
        : [{ label: t('board.drop'), icon: Archive, run: () => void state.save(card, { ...card, stage: 'dropped' }) }]),
      ...(card.origin === 'manual'
        ? [{ label: t('board.remove'), icon: Trash2, danger: true, run: () => void state.remove(card) }]
        : []),
    ];
  };
}
