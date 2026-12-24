import { Building2, Globe, Lock, User, UserRoundX } from 'lucide-react';
import type { Standing } from '../api/types';
import { useI18n } from '../i18n';
import { useKit } from './kit';

/** Whose a repository is. The account that runs an organization owns it, too. */
const RELATIONS = {
  own: { icon: User, tone: 'plain' },
  organization: { icon: Building2, tone: 'plain' },
  external: { icon: UserRoundX, tone: 'open' },
} as const;

function useWords(standing: Standing) {
  const { t } = useI18n();
  const place = t(standing.private ? 'standing.private' : 'standing.public');
  const whose = standing.relation && t(`standing.${standing.relation}`);
  const details = [
    `${standing.owner}/${standing.name}`,
    t(standing.private ? 'standing.private_hint' : 'standing.public_hint'),
    standing.relation && t(`standing.${standing.relation}_hint`, { owner: standing.owner }),
    standing.fork_of && t('standing.fork', { from: standing.fork_of }),
  ];
  return { place, whose, details: details.filter(Boolean).join('\n') };
}

/** Next to the name of the project that is open. */
export function StandingTags({ standing }: { standing: Standing }) {
  const { Tag } = useKit();
  const { place, whose, details } = useWords(standing);
  const relation = standing.relation && RELATIONS[standing.relation];
  return (
    <span className="standing">
      <Tag icon={standing.private ? Lock : Globe} title={details}>
        {place}
      </Tag>
      {relation && (
        <Tag icon={relation.icon} tone={relation.tone} title={details}>
          {whose}
        </Tag>
      )}
    </span>
  );
}

/** The same in one small line, where there is little room. */
export function StandingWords({ standing }: { standing: Standing }) {
  const { place, whose, details } = useWords(standing);
  const Place = standing.private ? Lock : Globe;
  const Whose = standing.relation && RELATIONS[standing.relation].icon;
  return (
    <span className="standing-words" title={details}>
      <span>
        <Place size={12} aria-hidden />
        {place}
      </span>
      {Whose && (
        <span>
          <Whose size={12} aria-hidden />
          {whose}
        </span>
      )}
    </span>
  );
}

/**
 * In the list, where most projects are one's own: a small sign for who can see
 * it, and a word only for those that belong to somebody else.
 */
export function StandingMark({ standing }: { standing: Standing }) {
  const { place, whose, details } = useWords(standing);
  const Icon = standing.private ? Lock : Globe;
  return (
    <span className="standing-mark" title={details}>
      <Icon size={13} role="img" aria-label={place} />
      {standing.relation === 'external' && <span className="standing-mark__external">{whose}</span>}
    </span>
  );
}
