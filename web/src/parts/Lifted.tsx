import { useLayoutEffect, useRef, type HTMLAttributes, type RefObject } from 'react';
import { grow, isLiquid, shrink } from '../lib/grow';
import { lens } from '../lib/lens';
import { pageTop, showOnTop } from '../lib/windows';

interface Props extends HTMLAttributes<HTMLDivElement> {
  /** What the menu belongs to. It comes out of it, and their right edges are in line. */
  at: RefObject<HTMLElement | null>;
  /** Opens upwards. */
  above?: boolean;
  /** For a panel with more in it: the side that is in line. It opens to where there is room, and never leaves the window. */
  side?: 'start' | 'end';
}

const MARGIN = 12;

/** A panel of glass takes the place of its button. Elsewhere it stands below or above it. */
function placePanel(menu: HTMLElement, button: DOMRect, side: 'start' | 'end') {
  const over = isLiquid() ? MARGIN - 4 : -6;
  const below = innerHeight - (isLiquid() ? button.top - over : button.bottom + 6) - MARGIN;
  const above = (isLiquid() ? button.bottom + over : button.top - 6) - pageTop() - MARGIN;
  menu.style.maxHeight = 'none';
  const up = menu.scrollHeight > below && above > below;
  menu.style.maxHeight = `${Math.floor(up ? above : below)}px`;
  const wanted = side === 'start' ? button.left - Math.max(over, 0) : button.right + Math.max(over, 0) - menu.offsetWidth;
  const left = Math.max(MARGIN, Math.min(wanted, innerWidth - menu.offsetWidth - MARGIN));
  // It keeps the edge at the button when what is in it becomes shorter or longer.
  menu.style.inset = up ? `auto auto ${innerHeight - button.bottom - (isLiquid() ? over : over - button.height)}px ${left}px`
    : `${isLiquid() ? button.top - over : button.bottom + 6}px auto auto ${left}px`;
}

/**
 * A menu at its button. It is above everything, messages included: they come
 * by themselves, and must not cover what the user has just opened.
 */
export function Lifted({ at, above = false, side, className = '', children, ...rest }: Props) {
  const element = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const menu = element.current!;
    const place = () => {
      const button = at.current!.getBoundingClientRect();
      if (side) return placePanel(menu, button, side);
      const right = `${innerWidth - button.right}px`;
      menu.style.inset = above
        ? `auto ${right} ${innerHeight - button.top + 12}px auto`
        : `${button.bottom + 8}px ${right} auto auto`;
    };
    // The size of a panel is only known once it is shown.
    showOnTop(menu);
    place();
    const from = at.current!.getBoundingClientRect();
    grow(menu, from);
    const forget = lens(menu);
    addEventListener('resize', place);
    return () => {
      removeEventListener('resize', place);
      // Whatever it belongs to can be gone already. Then this was its place.
      shrink(menu, at.current?.getBoundingClientRect() ?? from);
      forget?.();
    };
  }, [at, above, side]);
  return (
    <div ref={element} popover="manual" className={`menu lifted ${className}`} {...rest}>
      {children}
    </div>
  );
}
