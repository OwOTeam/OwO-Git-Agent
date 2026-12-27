import { realpathSync } from 'node:fs';
import type { CDPSession, Locator } from '@playwright/test';
import de from '../src/i18n/de.json' with { type: 'json' };
import en from '../src/i18n/en.json' with { type: 'json' };
import zh from '../src/i18n/zh-CN.json' with { type: 'json' };
import { conversations, list, user, uses } from './atWork';
import { settled } from './checks';
import { needs, showDesks, teller } from './workshop';
import { expect, open, speak, test } from './world';

test.use({ launchOptions: { ignoreDefaultArgs: ['--hide-scrollbars'] } });

const TICK = '\x60';
const FENCE = TICK.repeat(3);
const FIRST = {
  en: 'Check the worktree and keep the original message.',
  'zh-CN': '先核对工作树，然后保留这段说明。再核对一次换行和标点。',
  de: 'Donaudampfschifffahrtsgesellschaftskapitänsmützenherstellungsbetriebsratsvorsitzende'.repeat(2),
};
const LOOKS = [
  { language: 'en', width: 1360, labels: en },
  { language: 'zh-CN', width: 1024, labels: zh },
  { language: 'de', width: 860, labels: de },
] as const;

interface Glyph {
  text: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

function glyphs(scope: Node): Glyph[] {
  const walker = document.createTreeWalker(scope, NodeFilter.SHOW_TEXT);
  const range = document.createRange();
  const result: Glyph[] = [];
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    let at = 0;
    for (const text of node.textContent ?? '') {
      const end = at + text.length;
      // The mark that keeps the last empty line open has no glyph.
      if (/[^\s\u200b]/u.test(text)) {
        range.setStart(node, at);
        range.setEnd(node, end);
        const { x, y, width, height } = range.getBoundingClientRect();
        // The placeholder stays in the text layer, but takes no room.
        if (width || height) result.push({ text, x, y, width, height });
      }
      at = end;
    }
  }
  return result;
}

/** CDP can reach Chromium's real textarea text layer, which is hidden from the page. */
async function nativeGlyphs(cdp: CDPSession) {
  const { root } = await cdp.send('DOM.getDocument');
  const { nodeId } = await cdp.send('DOM.querySelector', { nodeId: root.nodeId, selector: '#commit-message' });
  const { node } = await cdp.send('DOM.describeNode', { nodeId, depth: -1, pierce: true });
  const shadow = node.shadowRoots?.find((one) => one.shadowRootType === 'user-agent');
  expect(shadow, 'the real textarea editor must be available').toBeDefined();
  const { object } = await cdp.send('DOM.resolveNode', { backendNodeId: shadow!.backendNodeId });
  const { result, exceptionDetails } = await cdp.send('Runtime.callFunctionOn', {
    objectId: object.objectId,
    functionDeclaration: 'function () { return (' + glyphs.toString() + ')(this); }',
    returnByValue: true,
  });
  await cdp.send('Runtime.releaseObject', { objectId: object.objectId! });
  expect(exceptionDetails).toBeUndefined();
  return result.value as Glyph[];
}

async function aligned(cdp: CDPSession, mirror: Locator) {
  const native = await nativeGlyphs(cdp);
  const drawn = await mirror.evaluate(glyphs);
  expect(native.length).toBeGreaterThan(100);
  expect(drawn.map((one) => one.text)).toEqual(native.map((one) => one.text));
  // Chromium lays out glyphs in fractions of a pixel. Compare all four edges.
  for (const axis of ['x', 'y', 'width', 'height'] as const) {
    const worst = Math.max(...drawn.map((glyph, at) => Math.abs(glyph[axis] - native[at]![axis])));
    expect(worst, 'largest glyph difference in ' + axis).toBeLessThan(0.5);
  }
}

for (const { language, width, labels } of LOOKS) {
  test('wrapped editor colours and native glyphs align in ' + language, async ({ page, world, ui }) => {
    await page.setViewportSize({ width, height: 860 });
    const repo = world.repo('shop');
    repo.write('README.md', 'first\n');
    repo.commit('first');
    repo.write('README.md', 'changed\n');
    await open(page, world, [repo]);
    await speak(page, language);
    if (language === 'de') await page.evaluate(() => { document.documentElement.style.fontSize = '150%'; });
    await expect(page.locator('html')).toHaveAttribute('lang', language);
    const field = page.getByRole('textbox', { name: labels['commit.message'], exact: true });
    const mirror = page.locator('.writing:has(#commit-message) > .writing__mirror');
    await expect(field).toHaveAttribute('data-kept', /.*/);
    await expect(field).toHaveAttribute('placeholder', labels['commit.placeholder']);
    await field.fill('Plain words');
    await expect(mirror).toHaveCount(0);
    const before = (await field.boundingBox())!.height;
    const source = [
      FIRST[language], '- ' + TICK + 'git status' + TICK, FENCE + 'js',
      '\tconst answer = 42; // Kommentar 注释', FENCE,
      ...Array.from({ length: 14 }, (_, at) => at + ' ' + FIRST[language] + '  ' + TICK + 'git diff' + TICK),
      '',
    ].join('\n');

    await field.fill(source);
    await expect(mirror.locator('.code-keyword')).toHaveText('const');
    await expect(mirror).toHaveAttribute('aria-hidden', 'true');
    await settled(page);
    if (ui === 'glass') expect((await field.boundingBox())!.height).toBeGreaterThan(before);
    const cdp = await page.context().newCDPSession(page);

    const scroll = (top: number) => field.evaluate((box: HTMLTextAreaElement, value) => {
      box.scrollTop = value;
      return box.scrollTop;
    }, top);
    await scroll(0);
    await expect.poll(() => mirror.evaluate((box) => box.scrollTop)).toBe(0);
    await aligned(cdp, mirror);
    const top = await scroll(110);
    expect(top).toBeGreaterThan(0);
    await expect.poll(() => mirror.evaluate((box) => box.scrollTop)).toBe(top);
    await aligned(cdp, mirror);

    if (ui === 'classic' && language === 'en') {
      await field.scrollIntoViewIfNeeded();
      const bounds = (await field.boundingBox())!;
      const grip = { x: bounds.x + bounds.width - 4, y: bounds.y + bounds.height - 4 };
      await page.mouse.move(grip.x, grip.y);
      await page.mouse.down();
      await page.mouse.move(grip.x, grip.y + 24, { steps: 4 });
      await page.mouse.up();
      await expect.poll(async () => (await field.boundingBox())!.height).toBeGreaterThan(bounds.height);
      await aligned(cdp, mirror);
    }

    const caret = FIRST[language].length;
    await field.evaluate((box: HTMLTextAreaElement, at) => {
      box.focus();
      box.setSelectionRange(at, at);
    }, caret);
    await page.keyboard.insertText('!');
    await expect(field).toHaveValue(source.slice(0, caret) + '!' + source.slice(caret));
    expect(await field.evaluate((box: HTMLTextAreaElement) => box.selectionStart)).toBe(caret + 1);
    await page.keyboard.press('ControlOrMeta+z');
    await expect(field).toHaveValue(source);
    await expect.poll(() => field.evaluate((box: HTMLTextAreaElement) => box.selectionStart)).toBe(caret);

    if (language === 'zh-CN') {
      await cdp.send('Input.imeSetComposition', { text: 'に', selectionStart: 1, selectionEnd: 1 });
      await expect(mirror).toHaveCount(0);
      await cdp.send('Input.insertText', { text: '日本語' });
      await expect(field).toHaveValue(source.slice(0, caret) + '日本語' + source.slice(caret));
      await expect(mirror.locator('.code-keyword')).toHaveText('const');
      expect(await field.evaluate((box: HTMLTextAreaElement) => box.selectionStart)).toBe(caret + 3);
    }

    await page.emulateMedia({ forcedColors: 'active' });
    await expect(mirror).toBeHidden();
    expect(await field.evaluate((box) => getComputedStyle(box).webkitTextFillColor)).not.toBe('rgba(0, 0, 0, 0)');
    await cdp.detach();
  });
}

test('conversation excerpts colour commands in the goal, the map and the desk question', async ({ page, world }) => {
  const command = TICK + 'git status' + TICK;
  await conversations(page, world, (repo) => teller(world, realpathSync(repo.path))('preview', {
    title: '[WIP] Check with ' + command,
    is: 'idle',
    lines: [
      user(12, 'Confirm the worktree using ' + command + '.'),
      uses(11, 'question', 'AskUserQuestion', {
        questions: [{
          question: 'May I run ' + command + ' here?',
          header: 'Worktree',
          multiSelect: false,
          options: [{ label: 'Here', description: 'This worktree' }, { label: 'Another', description: 'Another worktree' }],
        }],
      }),
    ],
  }));
  const name = 'Check with git status';
  const conversation = list(page, 'Claude Code').getByRole('button', { name, exact: true });
  await expect(conversation.locator('code')).toHaveText('git status');
  await conversation.click();
  const window = page.getByRole('dialog').filter({ has: page.locator('.actor-page') });
  await expect(window.locator('.prose code .code-title')).toHaveText(['git', 'status']);
  await page.keyboard.press('Escape');
  await expect(window).toBeHidden();

  const ways = page.getByRole('group', { name: 'How they are shown' });
  await ways.getByRole('button', { name: 'Map' }).click();
  const map = page.getByRole('region', { name: 'Map' });
  await expect(map.getByRole('button', { name, exact: true }).locator('code')).toHaveText('git status');
  await ways.getByRole('button', { name: 'Timeline' }).click();
  await expect(page.locator('.timeline__who').getByRole('button', { name, exact: true }).locator('code')).toHaveText('git status');

  await showDesks(page, 'en', 'flat', name);
  await expect(needs(page).locator('code .code-title')).toHaveText(['git', 'status']);
});

test('the MCP form colours its native command and environment fields', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('README.md', 'First\n');
  repo.commit('first');
  await open(page, world, [repo]);
  await page.locator('[data-tour="settings"]').filter({ visible: true }).first().click();
  await page.getByRole('tab', { name: 'MCP' }).click();
  await page.getByRole('button', { name: 'Add a server', exact: true }).click();
  const window = page.getByRole('dialog', { name: 'Add a server' });
  const command = window.getByRole('textbox', { name: /^Command/ });
  await command.fill('npx -y @example/demo');
  await expect(command).toHaveValue('npx -y @example/demo');
  await expect(window.locator('.writing--line .code-title')).toHaveText('npx');
  await expect(window.locator('.writing--line .code-attr')).toHaveText('-y');

  const variables = window.getByRole('textbox', { name: /^Environment variables/ });
  const source = '# Local tests\nMODE=local';
  await variables.fill(source);
  await expect(variables).toHaveValue(source);
  await expect(window.locator('.writing__mirror .code-attr', { hasText: 'MODE' })).toBeVisible();
  await expect(window.locator('.writing__mirror .code-comment')).toHaveText('# Local tests');
});
