import { Children, useLayoutEffect, useRef, useState, type HTMLAttributes, type MouseEvent, type ReactNode } from 'react';
import { flushSync } from 'react-dom';
import { buttonOf, fold, follow, stop, unfold } from '../lib/unfold';
import './moves.css';

interface UnfoldProps {
  /** It takes the room that is left there, such as the files below the list of projects, and scrolls by itself. */
  fills?: boolean;
  /** Of the element around what is in it, for example for the space between several parts. */
  className?: string;
  /** What can be seen. `false` or `null` folds it, and until it is shut it shows what it had before. */
  children: ReactNode;
}

/**
 * `<Unfold>{open && <Details />}</Unfold>`: pushes a part open and shut after a
 * click, so that what is below does not jump. Folded, it is not in the page at
 * all. The button that does it has `aria-expanded`.
 */
export function Unfold({ fills, className, children }: UnfoldProps) {
  const isOpen = children !== null && children !== undefined && children !== false;
  const box = useRef<HTMLDivElement>(null);
  const last = useRef(children);
  if (isOpen) last.current = children;
  // In the page while it is open, and until it has shut.
  const [isThere, setThere] = useState(isOpen);
  if (isOpen && !isThere) setThere(true);
  // Asked before the page changes: what shuts takes the focus with it.
  const hadFocus = box.current?.contains(document.activeElement) ?? false;
  const was = useRef(isOpen);
  const height = was.current && !isOpen ? box.current?.offsetHeight : undefined;
  useLayoutEffect(() => {
    if (was.current === isOpen || !box.current) return;
    was.current = isOpen;
    if (isOpen) return void unfold(box.current);
    if (hadFocus) buttonOf(box.current)?.focus();
    if (!fold(box.current, () => flushSync(() => setThere(false)), height)) setThere(false);
  }, [isOpen]);
  useLayoutEffect(() => (isThere && !fills && box.current ? follow(box.current) : undefined), [isThere, fills]);
  if (!isOpen && !isThere) return null;
  return (
    <div ref={box} className="unfold" data-fills={fills || undefined} inert={!isOpen}>
      <div className={className}>{last.current}</div>
    </div>
  );
}

interface DetailsProps extends Omit<HTMLAttributes<HTMLDetailsElement>, 'onToggle'> {
  /** Opens or shuts it from outside, for example because a search found something in it. That does not move. */
  open?: boolean;
  onToggle?: (open: boolean) => void;
  /** Of the element around what is in it. */
  inside?: string;
}

/**
 * `<details>` that is pushed open and shut in the same way. The `<summary>` is
 * its first child. Everything else is what the browser does: the keys, what it
 * says to screen readers, and that a search in the page opens it.
 */
export function Details({ className = '', open, onToggle, inside, children, ...rest }: DetailsProps) {
  const details = useRef<HTMLDetailsElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const [summary, ...content] = Children.toArray(children);
  /** Shut in a moment, and nobody can use what is in it any more. */
  const setFolding = (folds: boolean) => {
    details.current!.toggleAttribute('data-folding', folds);
    box.current!.inert = folds;
  };
  useLayoutEffect(() => {
    // Opened from outside while it was about to shut
    if (!open || !details.current!.hasAttribute('data-folding')) return;
    stop(box.current!);
    setFolding(false);
  }, [open]);
  useLayoutEffect(() => follow(box.current!), []);
  const onClick = (event: MouseEvent<HTMLDetailsElement>) => {
    const me = event.currentTarget;
    const target = event.target as Element;
    const pressed = target.closest('summary');
    // A link in the summary leads somewhere, and does not open anything.
    if (event.defaultPrevented || pressed?.parentElement !== me || target.closest('a, button, input, select')) return;
    if (me.open && !me.hasAttribute('data-folding')) {
      const shut = () => {
        me.open = false;
        setFolding(false);
      };
      if (!fold(box.current!, shut)) return;
      if (box.current!.contains(document.activeElement)) pressed.focus();
      setFolding(true);
    } else {
      const wasOpen = me.open;
      me.open = true;
      // Without a movement the browser opens it by itself.
      if (!unfold(box.current!) && !wasOpen) return void (me.open = false);
      setFolding(false);
    }
    event.preventDefault();
  };
  return (
    <details ref={details} className={`folds ${className}`} open={open} onToggle={onToggle && ((event) => onToggle(event.currentTarget.open))} onClick={onClick} {...rest}>
      {summary}
      <div ref={box} className="unfold">
        <div className={inside}>{content}</div>
      </div>
    </details>
  );
}
