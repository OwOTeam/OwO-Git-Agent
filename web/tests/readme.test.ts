import { describe, expect, test } from 'vitest';
import { preferredReadme, readmeLanguageName, readmeLink } from '../src/lib/readme';

const editions = [
  { path: 'docs/README.md', language: null },
  { path: 'docs/README.en.md', language: 'en' },
  { path: 'docs/README_de-DE.md', language: 'de-DE' },
  { path: 'docs/README-zh-TW.markdown', language: 'zh-TW' },
  { path: 'docs/README.zh-Hans.md', language: 'zh-Hans' },
  { path: 'docs/README.zh-CN.md', language: 'zh-CN' },
];

test('chooses a remembered README, an exact locale, a compatible locale, or the default', () => {
  expect(preferredReadme(editions, 'docs/README.en.md', 'zh-CN')).toBe('docs/README.en.md');
  expect(preferredReadme(editions, 'docs/README.md', 'en')).toBe('docs/README.md');
  expect(preferredReadme(editions, 'docs/README.old.md', 'en')).toBe('docs/README.en.md');
  expect(preferredReadme(editions, null, 'de')).toBe('docs/README_de-DE.md');
  expect(preferredReadme(editions, null, 'zh-CN')).toBe('docs/README.zh-CN.md');
  expect(preferredReadme(editions.slice(0, -1), null, 'zh-CN')).toBe('docs/README.zh-Hans.md');
  expect(preferredReadme(editions, null, 'it')).toBe('docs/README.md');
  expect(preferredReadme([], null, 'en')).toBe('');
});

test('shows language names in their own language', () => {
  expect(readmeLanguageName('en')).toBe('English');
  expect(readmeLanguageName('de')).toBe('Deutsch');
  expect(readmeLanguageName('zh-Hans')).toBe('简体中文');
  expect(readmeLanguageName('zh-CN')).toBe('简体中文');
});

describe('README links', () => {
  const repository = { url: 'https://github.com/ann/shop', default_branch: 'release/stable' };
  const link = (address: string) => readmeLink(address, 'docs/README.md', repository, editions);

  test.each([
    'README.en.md',
    './README.en.md',
    '/docs/README.en.md',
    'https://github.com/ANN/Shop/blob/release/stable/docs/README.en.md',
    'https://github.com/ann/shop/blob/refs/heads/release/stable/docs/README.en.md',
    'https://github.com/ann/shop/blob/release%2Fstable/docs/README%2Een.md?plain=1',
  ])('opens %s in the current page with its heading', (address) => {
    expect(link(`${address}#caf%C3%A9`)).toEqual({ page: 'docs/README.en.md', name: 'docs/README.en.md', anchor: 'café' });
  });

  test('keeps links to headings in the current README', () => {
    expect(link('#caf%C3%A9')).toEqual({ page: '', name: '', anchor: 'café' });
    expect(link('#100%')).toEqual({ page: '', name: '', anchor: '100%' });
  });

  test.each([
    '../README.en.md',
    './README.dev.md',
    './readme.en.md',
    'https://github.com/ann/shop/blob/main/docs/README.en.md',
    'https://github.com/ann/other/blob/release/stable/docs/README.en.md',
    'https://github.com.example/ann/shop/blob/release/stable/docs/README.en.md',
    'https://github.com@elsewhere.example/ann/shop/blob/release/stable/docs/README.en.md',
    'https://someone@github.com/ann/shop/blob/release/stable/docs/README.en.md',
  ])('leaves %s to the usual link handling', (address) => {
    expect(link(address)).toBeNull();
  });
});
