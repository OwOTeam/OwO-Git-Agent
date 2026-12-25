import { useLayoutEffect, useRef, type HTMLAttributes, type RefObject } from 'react';
import { showOnTop } from '../lib/windows';

interface Props extends HTMLAttributes<HTMLDivElement> {
  /** What the menu belongs to. Their right edges are in line. */
  at: RefObject<HTMLElement | null>;
  /** Opens upwards. */
  above?: boolean;
}

/**
 * A menu at its button. It is above everything, messages included: they come
 * by themselves, and must not cover what the user has just opened.
 */
export function Lifted({ at, above = false, className = '', children, ...rest }: Props) {
  const element = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const menu = element.current!;
    const place = () => {
      const button = at.current!.getBoundingClientRect();
      const right = `${innerWidth - button.right}px`;
      menu.style.inset = above
        ? `auto ${right} ${innerHeight - button.top + 12}px auto`
        : `${button.bottom + 8}px ${right} auto auto`;
    };
    place();
    showOnTop(menu);
    addEventListener('resize', place);
    return () => removeEventListener('resize', place);
  }, [at, above]);
  return (
    <div ref={element} popover="manual" className={`menu lifted ${className}`} {...rest}>
      {children}
    </div>
  );
}
