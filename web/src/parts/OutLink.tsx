import { ArrowUpRight, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { GitHubMark } from './GitHubMark';
import { useKit } from './kit';

/** A link in a text or a list that leaves the program. Its sign says so. */
export function OutLink({ href, icon: Icon = ArrowUpRight, children }: { href: string; icon?: LucideIcon; children: ReactNode }) {
  return (
    <a className="out-link" href={href} target="_blank" rel="noreferrer">
      <span>{children}</span>
      <Icon size={14} aria-hidden />
    </a>
  );
}

/** Next to buttons: the sign of GitHub, everywhere the same. */
export function GitHubLink({ href, label, hint = true }: { href: string; label: string; /** Not if something else explains it. */ hint?: boolean }) {
  const { names } = useKit();
  return (
    <a
      className={`${names.iconLink} github-link`}
      href={href}
      target="_blank"
      rel="noreferrer"
      aria-label={label}
      title={hint ? label : undefined}
    >
      <GitHubMark size={20} />
    </a>
  );
}
