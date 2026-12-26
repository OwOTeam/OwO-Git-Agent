import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { useKit } from '../../parts/kit';
import './talks.css';

export const Things = ({ children }: { children: ReactNode }) => <ul className="actor-things">{children}</ul>;

interface Props {
  icon: LucideIcon;
  onOpen?: () => void;
  note?: ReactNode;
  /** Ids of what explains the button. */
  describedBy?: string;
  children: ReactNode;
  /** A list of its own, one step further in. */
  below?: ReactNode;
}

/** Something that came of the work, and leads to where it is. */
export function Thing({ icon: Icon, onOpen, note, describedBy, children, below }: Props) {
  const { names } = useKit();
  return (
    <li>
      <span className="actor-thing__line">
        <Icon size={16} aria-hidden />
        {onOpen ? (
          <button type="button" className="actor-thing" aria-describedby={describedBy} onClick={onOpen}>
            {children}
          </button>
        ) : (
          <span className="actor-thing">{children}</span>
        )}
        {note && <span className={`actor-thing__note ${names.muted}`}>{note}</span>}
      </span>
      {below}
    </li>
  );
}
