import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';

const SOURCE = join(import.meta.dirname, '../src');
const all = (ending: string) => readdirSync(SOURCE, { recursive: true, encoding: 'utf8' }).filter((path) => path.endsWith(ending));

/**
 * `.letters li { display: grid }` also reaches the lists in a text that stands in a row. Its words were
 * once squeezed into three columns. A list with a class of its own says `.letters > li`.
 */
test('the look of a row does not reach the lists of a text in it', () => {
  const lists = new Set<string>();
  for (const path of all('.tsx')) {
    for (const [, names] of readFileSync(join(SOURCE, path), 'utf8').matchAll(/<(?:ul|ol|Gliding)\b[^<>]*?className="([^"]+)"/g)) {
      for (const name of names!.split(' ')) lists.add(name);
    }
  }
  expect(lists.size).toBeGreaterThan(40);
  const found: string[] = [];
  for (const path of all('.css')) {
    const text = readFileSync(join(SOURCE, path), 'utf8').replace(/\/\*[^]*?\*\//g, '');
    for (const [, selectors, rules] of text.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
      if (!/\bdisplay:/.test(rules!)) continue;
      for (const selector of selectors!.split(',')) {
        const name = /\.([\w-]+)(?:\[[^\]]*\]|:[\w-]+(?:\([^)]*\))?)* li\b/.exec(selector)?.[1];
        if (name && lists.has(name)) found.push(`${path}: ${selector.trim()}`);
      }
    }
  }
  expect(found).toEqual([]);
});
