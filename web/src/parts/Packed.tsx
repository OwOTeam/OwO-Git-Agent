import { useLayoutEffect, useRef, type ReactNode } from 'react';
import { Gliding } from './Gliding';

/** Height of one row of the grid. Small enough that nobody sees the rounding. */
const ROW = 4;

interface Props {
  as?: 'div' | 'ul';
  className?: string;
  /** Parts can go from one grid to another of the same name. */
  flock?: string;
  children: ReactNode;
}

/**
 * A grid without empty places: each part takes as many small rows as it is
 * high, so the next one moves up into the first gap where it fits. The order
 * in the page stays, and with it the order for the keyboard.
 */
export function Packed({ as = 'div', className = '', flock, children }: Props) {
  const box = useRef<HTMLElement>(null);
  const place = () => {
    const element = box.current!;
    const gap = Number.parseFloat(getComputedStyle(element).columnGap) || 0;
    for (const part of element.children as HTMLCollectionOf<HTMLElement>) part.style.gridRowEnd = `span ${Math.ceil((part.offsetHeight + gap) / ROW)}`;
  };
  useLayoutEffect(() => {
    place();
    const sizes = new ResizeObserver(place);
    for (const part of box.current!.children) sizes.observe(part);
    return () => sizes.disconnect();
  });
  return (
    <Gliding as={as} box={box} flock={flock} arrange={place} className={`packed ${className}`}>
      {children}
    </Gliding>
  );
}
