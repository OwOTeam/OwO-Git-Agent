import {
  Archive,
  ArrowDown,
  ArrowUp,
  BookOpen,
  Bot,
  CircleAlert,
  CircleCheck,
  CircleSlash,
  FileText,
  FolderInput,
  Hammer,
  MessageSquare,
  SquareArrowRight,
  SquareCheck,
  Tags,
  Trash2,
  UserRoundPlus,
} from 'lucide-react';
import type { Card, Project } from '../api/types';
import { useI18n } from '../i18n';
import { WEIGHTS } from '../lib/cardLabels';
import type { MenuEntry } from '../lib/menu';
import { placeOf, placesFor } from '../lib/places';
import { alt } from '../lib/platform';
import { AGENT_NAMES } from './agents';
import type { BoardState } from './board';
import { canClaim } from './cardClaims';
import { cardTitle, hasOpenBox, placeName, sourceOf } from './cardWords';
import { useWork } from './handover';
import { useOpenFile } from './openFile';
import { canMove } from './storing';
import { useOpenTalk } from './talk';

/** A card can come from many conversations. The latest are the useful ones. */
const TALKS = 3;

export function useCardMenu(project: Project, state: BoardState) {
  const { t } = useI18n();
  const talk = useOpenTalk(project);
  const show = useOpenFile();
  const work = useWork(project);
  /** With all conversations behind the card, or it would stay. */
  const bin = (card: Card) => state.trash.bin([...new Set(card.sources.map((source) => source.talk))], cardTitle(card, t));
  return (card: Card): MenuEntry[] => {
    const talks = card.workers.filter((worker) => worker.talk &&
      !(worker.task && state.tasks.get(worker.task)?.route)).slice(0, TALKS);
    const task = card.workers.find((worker) => worker.task)?.task;
    const places = placesFor(card);
    const steps = ([-1, 1] as const).filter((by) => state.order.canStep(card, by));
    return [
      { label: t('board.open'), icon: BookOpen, run: () => state.open(card.id) },
      ...(['done', 'archived', 'dropped'].includes(card.stage) ? [] : [{ label: t('work.start'), icon: Hammer, run: () => work.card(card) }]),
      null,
      // The card for old ticks is only a heap of what is over.
      ...(card.finished.length
        ? []
        : [
            { label: t('board.mark'), icon: Tags, run: () => state.mark(card.id) },
            {
              label: t('board.weight'),
              icon: CircleAlert,
              choices: WEIGHTS.map((weight) => ({
                id: String(weight),
                label: t(`board.weight_${weight}`),
                text: '!'.repeat(weight) || '–',
                on: card.weight === weight,
                run: () => void state.marks.weigh(card, weight),
              })),
            },
          ]),
      ...steps.map((by) => ({
        label: t(by < 0 ? 'board.step_up' : 'board.step_down'),
        icon: by < 0 ? ArrowUp : ArrowDown,
        hint: alt(by < 0 ? '↑' : '↓'),
        run: () => void state.order.step(card, by),
      })),
      null,
      ...talks.map((worker) => ({
        label: t('talk.go_on_with', { title: worker.title || t('board.untitled') }),
        icon: MessageSquare,
        hint: AGENT_NAMES[worker.agent],
        run: () => void talk.open(sourceOf(worker)),
      })),
      ...(task ? [{ label: t('board.who_task'), icon: Bot, run: () => state.claims.showTask(task) }] : []),
      ...(canClaim(card) ? [{ label: t('board.claim'), icon: UserRoundPlus, run: () => state.claims.open(card.id) }] : []),
      null,
      ...(card.file ? [{ label: t('board.open_file'), icon: FileText, run: () => show(card.file!.path) }] : []),
      ...(canMove(card) ? [{ label: t('storing.move'), icon: FolderInput, run: () => state.storing.move([card.id]) }] : []),
      ...(hasOpenBox(card) ? [{ label: t('board.tick'), icon: SquareCheck, run: () => void state.tick(card, true) }] : []),
      null,
      // Seen, and left where it is.
      ...(card.news ? [{ label: t('board.news_seen'), icon: CircleCheck, run: () => void state.save(card, { ...card, stage: 'archived' }) }] : []),
      ...places
        .filter((place) => place !== placeOf(card) && place !== 'dropped')
        .map((place) => ({
          label: t('board.move_to', { stage: placeName(place, t) }),
          icon: place === 'archived' ? Archive : SquareArrowRight,
          run: () => void state.move(card.id, place),
        })),
      null,
      ...(card.stage === 'dropped' || card.origin === 'manual' || !places.includes('dropped')
        ? []
        : [{ label: t('board.drop'), icon: CircleSlash, run: () => void state.save(card, { ...card, stage: 'dropped' }) }]),
      ...(card.origin === 'manual'
        ? [{ label: t('board.remove'), icon: Trash2, danger: true, run: () => void state.remove(card) }]
        : []),
      ...(card.origin === 'talk' && card.sources.length
        ? [{ label: t('board.trash_move'), icon: Trash2, run: () => void bin(card) }]
        : []),
    ];
  };
}
