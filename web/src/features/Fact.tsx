import { ChevronDown } from 'lucide-react';
import type { ReactNode } from 'react';
import { Details } from '../parts/Unfold';
import './fact.css';

interface Props {
  /** What the value is about. */
  label: string;
  value: string;
  /** The value to the last digit, when somebody points at it. */
  exact?: string;
  /** What comes next in importance, in small letters. */
  more?: string;
  /** How the value comes about. */
  children: ReactNode;
}

/** One value in a frame of its own, for the top of a page. A click unfolds the rest. */
export function Fact({ label, value, exact, more, children }: Props) {
  return (
    <Details className="fact">
      <summary>
        <span className="fact__label">{label}</span> <strong className="fact__value" title={exact}>{value}</strong>{' '}
        {more && <span className="fact__more">{more}</span>}
        <ChevronDown size={18} aria-hidden />
      </summary>
      <div className="fact__inside">{children}</div>
    </Details>
  );
}
