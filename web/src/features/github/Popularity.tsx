import { GitFork, Star } from 'lucide-react';
import type { Repository } from '../../api/types';
import { useI18n } from '../../i18n';

/** How many people starred and copied a public repository. */
export function Popularity({ repository }: { repository: Repository }) {
  const { t, compact } = useI18n();
  const counts = [
    { name: 'stars', icon: Star, count: repository.stars, page: 'stargazers' },
    { name: 'forks', icon: GitFork, count: repository.forks, page: 'forks' },
  ];
  if (repository.private) return null;
  return (
    <span className="hub-counts">
      {counts.map(({ name, icon: Icon, count, page }) =>
        count === null ? null : (
          <a
            key={name}
            href={`${repository.url}/${page}`}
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
