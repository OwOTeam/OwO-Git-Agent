import { ChevronRight } from 'lucide-react';
import type { ReactNode } from 'react';
import type { FoldState } from '../../lib/folds';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import { AccountMark } from './AccountMark';
import './accounts.css';

interface Props {
  /** Such as `codex` or `deepseek`: what is remembered as open, and whose figure it is. */
  id: string;
  name: string;
  tags?: ReactNode;
  /** The most important of what is in it, one text for each line. Open, the rows say the same. */
  summary: string[];
  /** Buttons for the whole account. */
  end?: ReactNode;
  state: FoldState;
  /** Rows: `<li>`. */
  children: ReactNode;
}

/** One account in a list of several, like a folder: shut it says what is left, open it has a row for each limit or key. */
export function AccountGroup({ id, name, tags, summary, end, state, children }: Props) {
  const { names } = useKit();
  const open = state.folds[id] ?? false;
  return (
    <li className="account-group">
      <div className="account-group__head">
        <button type="button" aria-expanded={open} onClick={() => state.change({ [id]: !open })}>
          <ChevronRight size={16} aria-hidden data-open={open || undefined} />
          <AccountMark of={id} name={name} />
          <span className="usage-list__text">
            <span className="usage-list__name">
              <strong>{name}</strong>
              {tags}
            </span>
            {!open && summary.map((line) => <span key={line} className={names.muted}>{line}</span>)}
          </span>
        </button>
        {end}
      </div>
      <Unfold>
        {open && (
          <ul className="usage-list account-group__in" aria-label={name}>
            {children}
          </ul>
        )}
      </Unfold>
    </li>
  );
}
