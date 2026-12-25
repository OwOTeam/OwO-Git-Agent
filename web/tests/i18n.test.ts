import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import de from '../src/i18n/de.json';
import en from '../src/i18n/en.json';
import zh from '../src/i18n/zh-CN.json';
import { browserLanguage, translate } from '../src/i18n';

const root = join(import.meta.dirname, '../..');

function sources(folder: string, ending: RegExp): string {
  return readdirSync(join(root, folder), { recursive: true, encoding: 'utf8' })
    .filter((name) => ending.test(name))
    .map((name) => readFileSync(join(root, folder, name), 'utf8'))
    .join('\n');
}

describe('texts', () => {
  it('have the same keys and placeholders in every language', () => {
    const holes = (text: string) => [...text.matchAll(/\{\{\w+\}\}/g)].map(String).sort();
    for (const texts of [zh, de] as Record<string, string>[]) {
      expect(Object.keys(texts)).toEqual(Object.keys(en));
      for (const [key, text] of Object.entries(en)) expect(holes(texts[key]!), key).toEqual(holes(text));
    }
  });

  it('have each key only once, because the last one would silently win', () => {
    for (const language of ['en', 'de', 'zh-CN']) {
      const keys = [...sources('web/src/i18n', new RegExp(`^${language}\\.json$`)).matchAll(/^ {2}"([^"]+)":/gm)].map((match) => match[1]!);
      expect(keys.length).toBe(Object.keys(en).length);
    }
  });

  it('exist for every key the interface uses', () => {
    const used = [...sources('web/src', /\.tsx?$/).matchAll(/\bt\(\s*'([\w.]+)'/g)].map((match) => match[1]!);
    expect(used.length).toBeGreaterThan(100);
    expect(used.filter((key) => !(key in en))).toEqual([]);
  });

  it('exist for every error the service can report', () => {
    const code = sources('crates', /src\/.*\.rs$/);
    const found = [
      ...code.matchAll(/EngineError::(?:new|code)\(\s*"([a-z_]+)"/g),
      ...code.matchAll(/code\(\s*[\d_]+,\s*"([a-z_]+)"/g),
    ].map((match) => match[1]!);
    // Shown on the command line only.
    const terminal = [
      'already_running',
      'not_running',
      'port_in_use',
      'request_failed',
      'start_failed',
      'install_failed',
      'no_random',
      'cancelled',
    ];
    const missing = new Set(found.filter((name) => !(`error.${name}` in en) && !terminal.includes(name)));
    expect([...missing]).toEqual([]);
  });
});

describe('translate', () => {
  it('uses the singular only where the language has one', () => {
    expect(translate('en', 'compare.files', { count: 1 })).toBe('1 changed file');
    expect(translate('de', 'compare.files', { count: 2 })).toBe('2 geänderte Dateien');
    expect(translate('zh-CN', 'compare.files', { count: 1 })).toBe('1 个文件不同');
  });

  it('shows the key when a text is missing', () => {
    expect(translate('de', 'nothing.here')).toBe('nothing.here');
  });

  it('picks the first language of the browser that is supported', () => {
    expect(browserLanguage(['fr-FR', 'de-AT', 'en'])).toBe('de');
    expect(browserLanguage(['zh-TW'])).toBe('zh-CN');
    expect(browserLanguage(['fr'])).toBe('en');
  });
});
