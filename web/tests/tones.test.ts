import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';

/** Rules that are about words, buttons and symbols in one place. */
const MEANT = ['.outcome .bad', '.menu button.danger', '.context-menu button.danger > svg'];

const source = join(import.meta.dirname, '../src');

function stylesIn(folder: string): string[] {
  return readdirSync(join(source, folder), { recursive: true, encoding: 'utf8' })
    .filter((file) => file.endsWith('.css'))
    .map((file) => join(source, folder, file));
}

/** The class a kit gives to each tone, as written in its file. */
function tonesOf(kit: string): string[] {
  const list = /const TONES = \{([^}]*)\}/.exec(readFileSync(join(source, kit), 'utf8'))?.[1] ?? '';
  return [...list.matchAll(/: '([\w-]+)'/g)].map(([, name]) => name!);
}

// The head of the page was once called like the tone of a stopped run, and its
// padding made a large grey box out of every such label.
test.each([
  ['glass', 'glass/partsKit.tsx'],
  ['classic', 'classic/kit.tsx'],
])('in the %s interface, the tone of a label means nothing by itself', (look, kit) => {
  const tones = tonesOf(kit);
  expect(tones).toContain('over');
  const found = [look, 'parts', 'features'].flatMap(stylesIn).flatMap((file) => {
    const css = readFileSync(file, 'utf8').replace(/\/\*[^]*?\*\//g, '');
    // Wherever it stands: `.over`, `div.over`, `:is(.over, .left)`. Only beside another class, as in `.tag.over` or
    // `.tag:is(.over, .late)`, does a tone mean something, and so does what lies inside of one, as in `.transfer.late p`.
    const selectors = [...css.matchAll(/([^{}]+)\{/g)]
      .map(([, selector]) => selector!.trim())
      .filter((selector) => !MEANT.includes(selector))
      // All labels inside of something: glass calls them `tag`, classic calls them `badge`.
      .map((selector) => selector.replace(/(?<=\S) :is\(\.tag, \.badge\)/g, ''))
      .map((selector) => selector.replace(/(\.[\w-]+):(is|not|has)\([^)]*\)/g, '$1'));
    return tones.filter((tone) => selectors.some((selector) => new RegExp(`(?<![\\w.-])[a-z]*\\.${tone}(?![\\w.-])`).test(selector))).map((tone) => `${file}: .${tone}`);
  });
  expect(found).toEqual([]);
});
