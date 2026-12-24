import { ArrowUpRight, Globe, Lock } from 'lucide-react';
import type { Repository } from '../../api/types';
import { useI18n } from '../../i18n';
import { HoverCard } from '../../parts/HoverCard';
import { useKit } from '../../parts/kit';
import { GitHubLink } from '../../parts/OutLink';
import { Address } from '../Address';
import { Popularity } from './Popularity';

/** The sign of GitHub. It leads to the repository and says which one it is. */
export function RepositoryLink({ repository }: { repository: Repository }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { owner, name, url, description } = repository;
  const full = `${owner}/${name}`;
  const Seen = repository.private ? Lock : Globe;
  return (
    <HoverCard
      label={full}
      link={<GitHubLink href={url} label={t('hub.open_repository', { name: full })} hint={false} />}
    >
      <div className="hub-card">
        <p className={`hub-card__owner ${names.muted}`}>
          <span>{owner}</span>
          <span>
            <Seen size={12} aria-hidden />
            {t(repository.private ? 'hub.private' : 'hub.public')}
          </span>
        </p>
        <a className="hub-card__name" href={url} target="_blank" rel="noreferrer" title={t('hub.open_page')}>
          <span>{name}</span>
          <ArrowUpRight size={16} aria-hidden />
        </a>
        {description && <p>{description}</p>}
        <Popularity repository={repository} />
        <Address text={url.replace(/^https?:\/\//, '')} copied={url} label={t('hub.copy_address')} />
      </div>
    </HoverCard>
  );
}
