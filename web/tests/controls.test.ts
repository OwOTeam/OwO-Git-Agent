import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, test } from 'vitest';
import { toolbarLines } from '../src/glass/Bar';
import { LanguageProvider } from '../src/i18n';
import { tabBreaks } from '../src/parts/useTabBreaks';
import { CloseButton } from '../src/parts/CloseButton';

test('a toolbar needs space for every tab and for equal ends, including gaps', () => {
  // 400 pixels left for the tabs: above the old 20rem minimum, but not enough.
  expect(toolbarLines(904, 401, 240, 12, 16)).toBe('two');
  expect(toolbarLines(904, 400, 240, 12, 16)).toBe('one');
  expect(toolbarLines(904, 400.25, 240, 12, 16)).toBe('two');
  expect(toolbarLines(904, 400, 100, 12, 26)).toBe('two');
  expect(toolbarLines(904, 400, 100, 12, 16)).toBe('one');
});

test('whole tabs balance by count even when the longest title is in the middle', () => {
  // A greedy wrap would leave the last of seven on its own.
  expect(tabBreaks([100, 90, 120, 100, 80, 80, 90], 330, 4)).toEqual([3, 5]);
  expect(tabBreaks([100, 90, 240, 100, 80, 80, 90], 360, 4)).toEqual([2, 4]);
  expect(tabBreaks([80, 80, 80, 80], 332, 4)).toEqual([]);
  expect(tabBreaks([80, 80, 80, 80], 331, 4)).toEqual([2]);
  expect(tabBreaks([500, 60, 60], 150, 4)).toEqual([1]);
});

test('only window closes reserve room above messages, file closes name the file', () => {
  const draw = (label?: string) => renderToStaticMarkup(createElement(LanguageProvider, {
    language: 'en',
    children: createElement(CloseButton, { label, onClick() {} }),
  }));
  expect(draw()).toContain('data-close="true"');
  expect(draw()).toContain('aria-label="Close"');
  const file = draw('Close test.ts');
  expect(file).toContain('class="close-button"');
  expect(file).toContain('aria-label="Close test.ts"');
  expect(file).toContain('title="Close test.ts"');
  expect(file).not.toContain('data-close');
  expect(file).not.toContain('>Close<');
});

const dir = join(import.meta.dirname, '../src');
const sources = readdirSync(dir, { recursive: true, encoding: 'utf8' })
  .filter((name) => name.endsWith('.tsx'))
  .map((name) => ({ name: name.replaceAll('\\', '/'), text: readFileSync(join(dir, name), 'utf8') }));

// The remaining two pages can migrate separately.
test('no new private window close controls', () => {
  const legacy = new Set(['features/desks/DeskCard.tsx', 'features/visits/RequestWindow.tsx']);
  const wrong: string[] = [];
  for (const { name, text } of sources) {
    const count = text.match(/<(?:button|Btn|Button|IconBtn|IconButton)\b[^<]*?['"]common\.close['"]/g)?.length ?? 0;
    if (count > (legacy.has(name) ? 1 : 0)) wrong.push(name);
  }
  expect(wrong).toEqual([]);
});

test('only the confirmation of a loss replaces the primary action with danger', () => {
  const found: string[] = [];
  for (const { name, text } of sources) {
    for (const [tag] of text.matchAll(/<(?:Button|Btn)\b[^<>]*?\b(?:kind|tone)=(?:["']danger["']|\{[^}]*['"]danger['"][^}]*\})/g)) {
      expect(tag, name).toContain("question.danger ? 'danger' : 'primary'");
      expect(tag, name).toContain('type="submit"');
      found.push(name);
    }
  }
  expect(found.sort()).toEqual(['classic/components/Notices.tsx', 'glass/Alerts.tsx']);
});
