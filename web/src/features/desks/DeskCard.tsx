import { X } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, type CSSProperties } from 'react';
import { CodeText } from '../code';
import type { Desk } from '../../api/desks';
import { useI18n } from '../../i18n';
import { listIsOpen, pageTop, showOnTop, windowIsOpen } from '../../lib/windows';
import type { DesksState } from '../../logic/desks';
import type { DeskWords } from '../../logic/deskWords';
import { useKit } from '../../parts/kit';
import { CardBody } from './CardBody';
import { isAsleep } from './DeskBox';
import { DeskNick } from './DeskNick';
import { Face } from './Face';

interface Props {
  desk: Desk;
  state: DesksState;
  words: DeskWords;
  tint: string;
  /** There is no room beside the desk, so it is a window of its own. */
  isNarrow: boolean;
}

const MARGIN = 12;
/** A click on one of these does something of its own. */
const CONTROLS = 'button, input, select, a, summary, label, [role="dialog"], dialog, .desk-times, .solid__view';

const placeOf = (id: string) => {
  const name = CSS.escape(id);
  return document.querySelector<HTMLElement>(`[data-desk="${name}"], [data-desk-row="${name}"]`);
};

export function DeskCard(props: Props) {
  const { desk, state, words, isNarrow } = props;
  const { Window, names } = useKit();
  if (!isNarrow) return <BesideDesk key={desk.id} {...props} />;
  return (
    <Window title={words.name(desk)} onClose={() => state.open(null)}>
      <p className="desk-card__nick-row">
        <DeskNick nick={words.nick(desk)} className="desk-card__nick" />
        <span className={names.muted}>{words.kind(desk)}</span>
      </p>
      <CardBody desk={desk} state={state} words={words} />
    </Window>
  );
}

/** Beside its desk, and the rest of the page stays as it is: the times can be moved meanwhile. */
function BesideDesk({ desk, state, words, tint }: Props) {
  const { t } = useI18n();
  const { IconButton, names } = useKit();
  const card = useRef<HTMLDivElement>(null);
  const { open } = state;
  const { id } = desk;

  useLayoutEffect(() => {
    const box = card.current!;
    const before = document.activeElement;
    showOnTop(box);
    box.focus({ preventScroll: true });
    return () => {
      // Whoever goes on elsewhere is not called back.
      if (!box.contains(document.activeElement) && document.activeElement !== document.body) return;
      if (before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
      else placeOf(id)?.querySelector('button')?.focus({ preventScroll: true });
    };
  }, [id]);

  useLayoutEffect(() => {
    const box = card.current!;
    const put = () => {
      const at = placeOf(id)?.getBoundingClientRect();
      const low = pageTop() + MARGIN;
      const beside = !at ? innerWidth : at.right + MARGIN + box.offsetWidth + MARGIN <= innerWidth ? at.right + MARGIN : at.left - MARGIN - box.offsetWidth;
      box.style.left = `${Math.max(MARGIN, Math.min(beside, innerWidth - box.offsetWidth - MARGIN))}px`;
      box.style.top = `${Math.max(low, Math.min(at?.top ?? low, innerHeight - box.offsetHeight - MARGIN))}px`;
    };
    put();
    const watch = new ResizeObserver(put);
    watch.observe(box);
    addEventListener('resize', put);
    addEventListener('scroll', put, true);
    return () => {
      watch.disconnect();
      removeEventListener('resize', put);
      removeEventListener('scroll', put, true);
    };
  }, [id]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented || listIsOpen() || windowIsOpen()) return;
      event.preventDefault();
      open(null);
    };
    const onPointer = (event: PointerEvent) => {
      if (event.target instanceof Element && !event.target.closest(CONTROLS)) open(null);
    };
    document.addEventListener('keydown', onKey);
    document.addEventListener('pointerdown', onPointer);
    return () => {
      document.removeEventListener('keydown', onKey);
      document.removeEventListener('pointerdown', onPointer);
    };
  }, [open]);

  return (
    <div ref={card} popover="manual" role="dialog" aria-label={words.name(desk)} tabIndex={-1} className="hover-card desk-card" style={{ '--desk-tint': tint } as CSSProperties}>
      <header>
        <Face agent={desk.agent} asleep={isAsleep(state.look(desk))} />
        <div>
          <h2><CodeText text={words.name(desk)} inline /></h2>
          <p className={names.muted}>
            <DeskNick nick={words.nick(desk)} className="desk-card__nick" />
            <span>{words.kind(desk)}</span>
          </p>
        </div>
        <IconButton icon={X} label={t('common.close')} onClick={() => open(null)} />
      </header>
      <CardBody desk={desk} state={state} words={words} />
    </div>
  );
}
