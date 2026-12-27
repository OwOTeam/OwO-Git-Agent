import { useCallback, useMemo, useRef } from 'react';
import { useI18n } from '../../i18n';
import { formatOf } from '../../lib/formats';
import { beginsWithTitle, resolvePath, type PageLink } from '../../lib/markdown';
import { showHeading } from '../../lib/wiki';
import { readHosted } from '../../logic/hosting';
import { useFindable } from '../../logic/find';
import { useOnlinePictures } from '../../logic/onlinePictures';
import { useKit } from '../../parts/kit';
import { FileIcon } from '../../parts/FileIcon';
import { FindBar } from '../find/FindBar';
import { Prose } from '../preview/Prose';
import type { SectionProps } from './GitHubView';
import { Popularity } from './Popularity';

/** What visitors of the repository read first. */
export function Home({ project, repository, readme, head }: SectionProps) {
  const { t } = useI18n();
  const { Card, Page, names } = useKit();
  const area = useRef<HTMLDivElement>(null);
  const online = useOnlinePictures();
  const { path = '', text = '' } = readme ?? {};
  useFindable(area, { slot: 'hub-home', fileKey: `${repository.url}:${path}` });
  const load = useCallback(
    async (address: string) => {
      const file = resolvePath(path, address);
      return file ? readHosted(project, file) : null;
    },
    [project.id, path],
  );
  /** Places on this page stay here, everything else in the repository opens on GitHub. */
  const link = useMemo(
    () => (address: string) => (address.startsWith('#') ? { page: '', name: '', anchor: address.slice(1) } : null),
    [],
  );
  const outside = useMemo(() => {
    const base = `${repository.url}/blob/${repository.default_branch}/`;
    return (address: string) => {
      const [file = '', anchor] = address.split('#');
      const found = resolvePath(path, file);
      return found && base + found.split('/').map(encodeURIComponent).join('/') + (anchor ? `#${anchor}` : '');
    };
  }, [repository.url, repository.default_branch, path]);
  const follow = ({ anchor }: PageLink) => showHeading(area.current, decodeURIComponent(anchor));
  const markdown = formatOf(path) === 'markdown';
  const titled = useMemo(() => markdown && beginsWithTitle(text), [markdown, text]);
  const counts = repository.private ? null : <Popularity repository={repository} />;
  return (
    <Page label={t('hub.home')}>
      <div className="hub-home">
        <div className="hub-home__head">{head}</div>
        <FindBar slot="hub-home" />
        <div className="hub-home__text" ref={area} tabIndex={0} role="region" aria-label={path}>
          {counts && !titled && (
            <div className="prose-title">
              <h2>{repository.name}</h2>
              {counts}
            </div>
          )}
          {repository.description && <p className={names.muted}>{repository.description}</p>}
          <Card>
            <p className={`hub-home__file ${names.muted}`}>
              <FileIcon path={path} size={16} />
              {path}
            </p>
            {markdown ? (
              <Prose {...{ text, load, online, link, outside }} figures onLink={follow} beside={titled && counts} />
            ) : (
              <pre className="hub-home__plain">{text}</pre>
            )}
          </Card>
        </div>
      </div>
    </Page>
  );
}
