import { Check, Cloud, GitBranch, Tag, type LucideIcon } from 'lucide-react';
import type { Label } from '../api/types';
import { useI18n } from '../i18n';
import { useKit, type Tone } from './kit';

const LOOKS: Record<Label['kind'], { icon: LucideIcon; tone: Tone }> = {
  branch: { icon: GitBranch, tone: 'plain' },
  remote: { icon: Cloud, tone: 'plain' },
  // Yellow in both interfaces and themes, as in Sublime Merge.
  tag: { icon: Tag, tone: 'tag' },
};

/** What Git writes next to a commit, without pointers that only repeat a branch. */
export const readLabels = (texts: string[], remotes: ReadonlySet<string>): Label[] =>
  texts.filter((text) => !text.endsWith('/HEAD')).map((text) => readLabel(text, remotes));

/** Reads one of them: `HEAD -> main`, `origin/main`, `tag: v1`. */
export function readLabel(text: string, remotes: ReadonlySet<string>): Label {
  if (text.startsWith('tag: ')) return { kind: 'tag', name: text.slice(5), current: false };
  if (text.startsWith('HEAD -> ')) return { kind: 'branch', name: text.slice(8), current: true };
  const remote = remotes.has(text.split('/')[0]!) && text.includes('/');
  return { kind: remote ? 'remote' : 'branch', name: text, current: text === 'HEAD' };
}

/** Names are always complete. Only their number is limited. The branch that is checked out comes first and says so. */
export function Labels({ labels, most = Infinity }: { labels: Label[]; most?: number }) {
  const { Tag, names } = useKit();
  const { t } = useI18n();
  const sorted = [...labels].sort((a, b) => Number(b.current) - Number(a.current));
  // One more takes as much room as saying that there is one more.
  const shown = sorted.length <= most + 1 ? sorted : sorted.slice(0, most);
  const rest = sorted.slice(shown.length);
  return (
    <span className="labels">
      {shown.map((label) => (
        <Tag
          key={label.kind + label.name}
          icon={label.current ? Check : LOOKS[label.kind].icon}
          tone={label.current ? 'current' : LOOKS[label.kind].tone}
        >
          <span>{label.name}</span>
          {label.current && <span className="labels__here">{t('branch.current')}</span>}
        </Tag>
      ))}
      {rest.length > 0 && (
        <span className={names.muted} title={rest.map((label) => label.name).join('\n')}>
          +{rest.length}
        </span>
      )}
    </span>
  );
}
