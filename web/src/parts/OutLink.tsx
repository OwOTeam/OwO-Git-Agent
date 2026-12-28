import { ArrowUpRight, ExternalLink, type LucideIcon } from 'lucide-react';
import type { MouseEvent, ReactNode } from 'react';
import { GitHubMark } from './GitHubMark';
import { useKit } from './kit';

/** A link in a text or a list that leaves the program. Its sign says so. */
export function OutLink({ href, icon: Icon, children }: { href: string; icon?: LucideIcon; children: ReactNode }) {
  return (
    <a className="out-link" href={href} target="_blank" rel="noreferrer">
      <span>{children}</span>
      {Icon && <Icon size={14} aria-hidden />}
      <ArrowUpRight size={14} aria-hidden />
    </a>
  );
}

/** The first thing to do in a window, when it is done on another page. */
export function LinkButton({ href, icon: Icon = ExternalLink, onOpen, children }: { href: string; icon?: LucideIcon; onOpen?: () => void; children: ReactNode }) {
  // The middle button opens it as well, the right one only a menu.
  const onAuxClick = ({ button }: MouseEvent) => button === 1 && onOpen?.();
  return (
    <a className="link-button" href={href} target="_blank" rel="noreferrer" onClick={onOpen} onAuxClick={onAuxClick}>
      <Icon size={16} aria-hidden />
      <span>{children}</span>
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
