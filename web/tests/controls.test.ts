import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createElement, type ReactNode } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { X } from 'lucide-react';
import { expect, test } from 'vitest';
import { toolbarLines } from '../src/glass/Bar';
import { LanguageProvider } from '../src/i18n';
import { KitProvider, useKit, type Kit } from '../src/parts/kit';

test('a toolbar needs space for every tab and for equal ends, including gaps', () => {
  // 400 pixels left for the tabs: above the old 20rem minimum, but not enough.
  expect(toolbarLines(904, 401, 240, 12, 16)).toBe('two');
  expect(toolbarLines(904, 400, 240, 12, 16)).toBe('one');
  expect(toolbarLines(904, 400.25, 240, 12, 16)).toBe('two');
  expect(toolbarLines(904, 400, 100, 12, 26)).toBe('two');
  expect(toolbarLines(904, 400, 100, 12, 16)).toBe('one');
});

test('the existing labelled file action is a neutral icon, other X actions keep their words', () => {
  const File = ({ label }: { label?: string }) => {
    const { Button } = useKit();
    return createElement(Button, { icon: X, label, kind: 'quiet', onClick() {}, children: 'Close' });
  };
  const button: Kit['Button'] = ({ children }): ReactNode => createElement('button', null, children);
  const draw = (label?: string) => renderToStaticMarkup(createElement(LanguageProvider, {
    language: 'en',
    children: createElement(KitProvider, { value: { Button: button } as Kit, children: createElement(File, { label }) }),
  }));
  expect(draw('Close test.ts')).toContain('class="close-button"');
  expect(draw('Close test.ts')).toContain('aria-label="Close test.ts"');
  expect(draw('Close test.ts')).not.toContain('>Close<');
  expect(draw()).toBe('<button>Close</button>');
});

const dir = join(import.meta.dirname, '../src');
const sources = readdirSync(dir, { recursive: true, encoding: 'utf8' })
  .filter((name) => name.endsWith('.tsx'))
  .map((name) => ({ name: name.replaceAll('\\', '/'), text: readFileSync(join(dir, name), 'utf8') }));

// Existing icon adapters in the two shells remain supported. New windows should
// use the kit Window or CloseButton instead of drawing an X of their own.
test('no new private window close controls', () => {
  const adapters = new Set([
    'classic/components/ui.tsx', 'glass/Window.tsx', 'glass/Sheet.tsx',
    'classic/components/Assistant.tsx', 'features/desks/DeskCard.tsx',
  ]);
  // These existing text actions belong to their pages. A migration can remove
  // an entry without requiring another exception for any new button.
  const legacy = new Map([
    ['features/files/FileView.tsx', 1], ['features/visits/RequestWindow.tsx', 1],
    ['features/takeover/FirstCommit.tsx', 3], ['features/submodules/UpdateSubmodules.tsx', 1],
    ['features/submodules/NewestSubmodule.tsx', 1], ['features/pack/PackWindow.tsx', 1],
    ['features/mcp/RunWindow.tsx', 1], ['features/mcp/ServerWindow.tsx', 1],
    ['features/mcp/MarketServerWindow.tsx', 1],
  ]);
  const wrong: string[] = [];
  for (const { name, text } of sources) {
    for (const [tag] of text.matchAll(/<(?:button|Btn|Button|IconBtn|IconButton)\b[^<]*?['"]common\.close['"]/g)) {
      if (adapters.delete(name) && /^<Icon(?:Btn|Button)\b/.test(tag) && tag.includes('icon={X}')) continue;
      const left = legacy.get(name) ?? 0;
      if (!left || !tag.startsWith('<Button ')) wrong.push(name);
      legacy.set(name, left - 1);
    }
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
