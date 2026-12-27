import { GitFork, Star } from 'lucide-react';
import type { Repository } from '../../api/types';
import { useI18n } from '../../i18n';

/**
 * How many people starred and copied a public repository. They lead to the
 * repository itself: whoever is not signed in gets a 404 for the list of stars.
 */
export function Popularity({ repository }: { repository: Repository }) {
  const { t, compact } = useI18n();
  const counts = [
    { name: 'stars', icon: Star, count: repository.stars },
    { name: 'forks', icon: GitFork, count: repository.forks },
  ];
  if (repository.private) return null;
  return (
    <span className="hub-counts">
      {counts.map(({ name, icon: Icon, count }) =>
        count === null ? null : (
          <a
            key={name}
            href={repository.url}
            target="_blank"
            rel="noreferrer"
            aria-label={t(`hub.${name}`, { count })}
            title={t(`hub.${name}`, { count })}
          >
            <Icon size={14} aria-hidden />
            {compact(count)}
          </a>
        ),
      )}
    </span>
  );
}
