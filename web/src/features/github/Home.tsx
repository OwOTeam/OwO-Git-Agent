import { Languages } from 'lucide-react';
import { useCallback, useLayoutEffect, useMemo, useRef } from 'react';
import { useI18n } from '../../i18n';
import { formatOf } from '../../lib/formats';
import { resolvePath, type PageLink } from '../../lib/markdown';
import { readmeLanguageName, readmeLink, type ReadmeEdition } from '../../lib/readme';
import { showHeading } from '../../lib/wiki';
import { useFindable } from '../../logic/find';
import { readHosted } from '../../logic/hosting';
import { useOnlinePictures } from '../../logic/onlinePictures';
import { useReadme } from '../../logic/readme';
import { Dropped, Option } from '../../parts/Dropped';
import { useKit } from '../../parts/kit';
import { FileIcon } from '../../parts/FileIcon';
import { FindBar } from '../find/FindBar';
import { Prose } from '../preview/Prose';
import type { SectionProps } from './GitHubView';
import { Popularity } from './Popularity';

/** What visitors of the repository read first. */
export function Home({ project, repository, readme, head }: SectionProps) {
  const { t } = useI18n();
  const { Page, Loading, names } = useKit();
  const area = useRef<HTMLDivElement>(null);
  const online = useOnlinePictures();
  const { editions, visible, starting, path, jump, select } = useReadme(project, repository, readme);
  const text = visible?.text ?? '';
  const { url, default_branch } = repository;
  useFindable(area, { slot: 'hub-home', fileKey: JSON.stringify([project.id, url, default_branch, path]) });
  const load = useCallback(
    async (address: string) => {
      const file = resolvePath(path, address);
      return file ? readHosted(project, file) : null;
    },
    [project.id, path],
  );
  const link = useCallback(
    (address: string) => readmeLink(address, path, { url, default_branch }, editions),
    [path, url, default_branch, editions],
  );
  const outside = useMemo(() => {
    const base = `${url}/blob/${default_branch}/`;
    return (address: string) => {
      const [file = '', anchor] = address.split('#');
      const found = resolvePath(path, file);
      return found && base + found.split('/').map(encodeURIComponent).join('/') + (anchor ? `#${anchor}` : '');
    };
  }, [url, default_branch, path]);
  const follow = ({ page, anchor }: PageLink) => {
    if (page) select(page, anchor);
    else showHeading(area.current, anchor);
  };
  useLayoutEffect(() => {
    if (!jump) return;
    area.current?.focus({ preventScroll: true });
    if (jump.anchor) showHeading(area.current, jump.anchor);
  }, [jump]);
  const markdown = formatOf(path) === 'markdown';
  return (
    <Page label={t('hub.home')}>
      <div className="hub-home">
        <div className="hub-home__head">{head}</div>
        <FindBar slot="hub-home" />
        <div className="hub-home__text" ref={area} tabIndex={0} role="region" aria-label={path}>
          {/* What the program knows about the repository, apart from what its README says. */}
          <section className="hub-part hub-part--about" aria-label={repository.name}>
            <div className="hub-part__name">
              <h2>
                <span>{repository.owner} /</span> {repository.name}
              </h2>
              <Popularity repository={repository} />
            </div>
            {repository.description && <p className={names.muted}>{repository.description}</p>}
          </section>
          <article className="hub-part">
            <header className="hub-part__head">
              <p className="hub-part__file">
                <FileIcon path={path} size={16} />
                <span>{path}</span>
              </p>
              {editions.length > 1 && <ReadmeLanguages editions={editions} path={path} select={select} />}
            </header>
            <div className="hub-part__text" lang={starting ? undefined : visible?.language ?? undefined}>
              {starting ? <Loading /> : markdown ? (
                <Prose {...{ text, load, online, link, outside }} figures onLink={follow} />
              ) : (
                <pre className="hub-home__plain">{text}</pre>
              )}
            </div>
          </article>
        </div>
      </div>
    </Page>
  );
}

function ReadmeLanguages({ editions, path, select }: { editions: ReadmeEdition[]; path: string; select: (path: string) => void }) {
  const { t } = useI18n();
  const { Views } = useKit();
  const label = t('hub.readme_language');
  const options = useMemo(() => editions.map(({ path, language }) => ({
    id: path,
    language: language ?? undefined,
    name: language ? readmeLanguageName(language) : t('hub.readme_default'),
  })), [editions, t]);
  if (options.length <= 5) {
    return <Views label={label} value={path} onChange={select} options={options.map(({ id, language, name }) => ({
      id, label: <span lang={language} title={id}>{name}</span>,
    }))} />;
  }
  const chosen = options.find((option) => option.id === path);
  return (
    <Dropped label={label} icon={Languages} side="end" spoken={chosen?.name} value={<span lang={chosen?.language}>{chosen?.name}</span>}>
      {(close) => options.map(({ id, name }) => (
        <Option key={id} title={name} chosen={id === path} onChoose={() => { select(id); close(); }} />
      ))}
    </Dropped>
  );
}
