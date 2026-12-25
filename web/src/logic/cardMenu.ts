import { Archive, BookOpen, CircleCheck, CircleSlash, FileText, Hammer, MessageSquare, SquareArrowRight, SquareCheck, Trash2 } from 'lucide-react';
import type { Card, Project } from '../api/types';
import { useI18n } from '../i18n';
import type { MenuEntry } from '../lib/menu';
import { AGENTS } from './agents';
import { placeOf, placesFor } from '../lib/places';
import { hasOpenBox, placeName, type BoardState } from './board';
import { useWork } from './handover';
import { useOpenFile } from './openFile';
import { useOpenTalk } from './talk';

/** A card can come from many conversations. The latest are the useful ones. */
const TALKS = 3;

export function useCardMenu(project: Project, state: BoardState) {
  const { t } = useI18n();
  const talk = useOpenTalk(project);
  const show = useOpenFile();
  const work = useWork(project);
  return (card: Card): MenuEntry[] => {
    const talks = [...new Map(card.sources.map((source) => [source.talk, source])).values()].slice(0, TALKS);
    const places = placesFor(card);
    return [
      { label: t('board.open'), icon: BookOpen, run: () => state.open(card.id) },
      ...(['done', 'archived', 'dropped'].includes(card.stage) ? [] : [{ label: t('work.start'), icon: Hammer, run: () => work.card(card) }]),
      null,
      ...talks.map((source) => ({
        label: t('talk.go_on_with', { title: source.title || t('board.untitled') }),
        icon: MessageSquare,
        hint: AGENTS[source.agent],
        run: () => void talk.open(source),
      })),
      null,
      ...(card.file ? [{ label: t('board.open_file'), icon: FileText, run: () => show(card.file!.path) }] : []),
      ...(hasOpenBox(card) ? [{ label: t('board.tick'), icon: SquareCheck, run: () => void state.tick(card, true) }] : []),
      null,
      // Seen, and left where it is.
      ...(card.news ? [{ label: t('board.news_seen'), icon: CircleCheck, run: () => void state.save(card, { ...card, stage: 'archived' }) }] : []),
      ...places
        .filter((place) => place !== placeOf(card) && place !== 'dropped')
        .map((place) => ({
          label: t('board.move_to', { stage: placeName(place, t) }),
          icon: place === 'archived' ? Archive : SquareArrowRight,
          run: () => state.move(card.id, place),
        })),
      null,
      ...(card.stage === 'dropped' || card.origin === 'manual' || !places.includes('dropped')
        ? []
        : [{ label: t('board.drop'), icon: CircleSlash, run: () => void state.save(card, { ...card, stage: 'dropped' }) }]),
      ...(card.origin === 'manual'
        ? [{ label: t('board.remove'), icon: Trash2, danger: true, run: () => void state.remove(card) }]
        : []),
    ];
  };
}
