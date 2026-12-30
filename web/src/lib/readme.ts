import type { Readme, Repository } from '../api/types';
import { resolvePath, type PageLink } from './markdown';

export type ReadmeEdition = Pick<Readme, 'path' | 'language'>;

/** Use the remembered file first, then the best match for the interface language. */
export function preferredReadme(editions: readonly ReadmeEdition[], remembered: string | null, language: string) {
  if (remembered && editions.some(({ path }) => path === remembered)) return remembered;
  const wanted = new Intl.Locale(language);
  const script = wanted.maximize().script;
  const matching = editions.flatMap(({ path, language }) => language ? [{ path, locale: new Intl.Locale(language) }] : [])
    .filter(({ locale }) => locale.language === wanted.language);
  const best = matching.find(({ locale }) => locale.baseName === wanted.baseName)
    ?? matching.find(({ locale }) => locale.maximize().script === script)
    ?? matching[0];
  return (best ?? editions[0])?.path ?? '';
}

export function readmeLanguageName(language: string) {
  if (language === 'zh-CN' || language === 'zh-Hans') return '简体中文';
  if (language === 'zh-TW' || language === 'zh-Hant') return '繁體中文';
  return new Intl.DisplayNames([language], { type: 'language' }).of(language) ?? language;
}

function decoded(value: string) {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

function githubReadme(address: string, repository: Pick<Repository, 'url' | 'default_branch'>, editions: readonly ReadmeEdition[]) {
  const url = URL.parse(address, 'https://github.com');
  const repo = URL.parse(repository.url);
  if (!url || !repo || !['https:', 'http:'].includes(url.protocol) || url.host !== 'github.com' || url.username || url.password) return null;
  const [, owner, name, view, ...rest] = url.pathname.split('/');
  if (!owner || !name || !['blob', 'raw'].includes(view ?? '')) return null;
  if (`/${owner}/${name}`.toLowerCase() !== repo.pathname.replace(/\/$/, '').toLowerCase()) return null;
  const location = decoded(rest.join('/'));
  const branch = `${repository.default_branch}/`;
  const found = editions.find(({ path }) => location === branch + path || location === `refs/heads/${branch}${path}`);
  return found?.path ?? null;
}

/** Only this page and the server's list of README files can be opened in place. */
export function readmeLink(
  address: string,
  from: string,
  repository: Pick<Repository, 'url' | 'default_branch'>,
  editions: readonly ReadmeEdition[],
): PageLink | null {
  const hash = address.indexOf('#');
  const anchor = hash === -1 ? '' : decoded(address.slice(hash + 1));
  if (address.startsWith('#')) return { page: '', name: '', anchor };
  const path = /^[a-z][a-z\d+.-]*:|^\/\//i.test(address)
    ? githubReadme(address, repository, editions)
    : resolvePath(from, address);
  return path && editions.some((edition) => edition.path === path) ? { page: path, name: path, anchor } : null;
}
