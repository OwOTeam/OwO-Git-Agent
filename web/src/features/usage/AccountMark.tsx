import type { Program } from '../../api/types';
import { shortName } from '../../lib/shortName';
import { Face } from '../desks/Face';
import './accounts.css';

const PROGRAMS: Program[] = ['claude', 'codex', 'antigravity'];

/** In front of an account, so that it is found at a glance: the figure of a program, or two letters. The name stands beside it. */
export function AccountMark({ of, name }: { of: string; name: string }) {
  const program = PROGRAMS.find((one) => one === of);
  return (
    <span className="account-mark" aria-hidden>
      {program ? <Face agent={program} /> : shortName(name)}
    </span>
  );
}
