import { useLayoutEffect, useRef, type ReactNode } from 'react';

/** Height of one row of the grid. Small enough that nobody sees the rounding. */
const ROW = 4;

interface Props {
  as?: 'div' | 'ul';
  className?: string;
  children: ReactNode;
}

/**
 * A grid without empty places: each part takes as many small rows as it is
 * high, so the next one moves up into the first gap where it fits. The order
 * in the page stays, and with it the order for the keyboard.
 */
export function Packed({ as: Tag = 'div', className = '', children }: Props) {
  const box = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const element = box.current!;
    const parts = [...element.children] as HTMLElement[];
    const place = () => {
      const gap = Number.parseFloat(getComputedStyle(element).columnGap) || 0;
      for (const part of parts) part.style.gridRowEnd = `span ${Math.ceil((part.offsetHeight + gap) / ROW)}`;
    };
    place();
    const sizes = new ResizeObserver(place);
    for (const part of parts) sizes.observe(part);
    return () => sizes.disconnect();
  });
  return (
    <Tag ref={box as never} className={`packed ${className}`}>
      {children}
    </Tag>
  );
}
