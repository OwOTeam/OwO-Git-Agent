import type { Page } from '@playwright/test';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { check, settled } from './checks';
import { hosted, signedIn } from './hub';
import { test } from './outside';
import { expect, open, openView, speak, useModel, type World } from './world';

const block = (kind: string, text: string) => `\`\`\`${kind}\n${text}\n\`\`\`\n\n`;

const FLOW = `flowchart LR
  A[Start] --> B{Ready?}
  B -->|yes| C(Merge)
  B -->|no| D[Fix it] --> B
  style D fill:#fff3bf,stroke:#b08800`;

const TALK = `sequenceDiagram
  participant Browser
  participant Service
  Browser->>Service: GET /files
  Note right of Service: reads Git
  Service-->>Browser: 200 OK`;

const NOTES = `# Notes

The energy is $E = mc^2$, and it costs $5 to $10.

$$
\\int_0^\\infty e^{-x^2}\\,dx = \\frac{\\sqrt{\\pi}}{2}
$$

${block('mermaid', FLOW)}${block('mermaid', TALK)}${block('math', '\\left( \\sum_{i=1}^{n} i \\right) = \\frac{n(n+1)}{2}')}`;

const WRONG = `Half of $\\frac{a}{\\unknown}$ is here.\n\n${block('mermaid', 'flowchart LR\n  A --> B\n  B -- [x')}Text goes on.\n`;

/** The page asks nobody but the service, whatever a text says. */
function strangers(page: Page) {
  const asked: string[] = [];
  page.on('request', (request) => {
    const { protocol, hostname } = new URL(request.url());
    if (protocol.startsWith('http') && hostname !== '127.0.0.1') asked.push(request.url());
  });
  return asked;
}

/** Shows a text as a new file. */
async function show(page: Page, world: World, text: string) {
  const repo = world.repo('notes');
  repo.write('code.txt', 'one\n');
  repo.commit('first');
  repo.write('notes.md', text);
  await open(page, world, [repo]);
  return repo;
}

const picture = (page: Page, words: string | RegExp) => page.getByAltText(words);

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'de', scheme: 'light', width: 320 },
  { language: 'en', scheme: 'dark', width: 320 },
] as const;

for (const { language, scheme, width } of LOOKS) {
  test(`diagrams and formulas look right: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui }) => {
    const asked = strangers(page);
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width, height: 860 });
    await show(page, world, NOTES + WRONG);
    await speak(page, language);
    // Here the list of files comes first, and the text is a page of its own.
    if (ui === 'glass' && width < 1024) await page.getByRole('button', { name: /notes\.md$/ }).first().click();
    await page.mouse.move(0, 0);
    await expect(page.locator('math')).toHaveCount(3);
    await expect(picture(page, /Start, Ready\?/)).toBeVisible();
    await expect(picture(page, /GET \/files/)).toHaveJSProperty('complete', true);
    // Money stays money.
    await expect(page.getByText('$5')).toBeVisible();
    await page.evaluate(() => document.fonts.ready);
    const name = `${ui}-figures-${language}-${scheme}-${width}`;
    await check(page, `${name}-1`);
    await picture(page, /GET \/files/).scrollIntoViewIfNeeded();
    await check(page, `${name}-2`);
    // What is wrong keeps its source, says where, and the rest goes on.
    await expect(page.locator('.figure-note')).toHaveCount(2);
    await expect(page.locator('.figure-note').first()).toContainText('\\unknown');
    await expect(page.locator('.figure-note').last()).toContainText('3');
    await expect(page.locator('.figure pre').last()).toContainText('B -- [x');
    await page.getByText('Text goes on.').scrollIntoViewIfNeeded();
    await check(page, `${name}-3-wrong`);
    expect(asked).toEqual([]);
  });
}

test('formulas are drawn by the browser, with letters that come with the program', async ({ page, world }) => {
  await show(page, world, NOTES);
  await expect(page.locator('math')).toHaveCount(3);
  await page.evaluate(() => document.fonts.ready);
  expect(await page.evaluate(() => [...document.fonts].filter((font) => font.family === 'STIX2').map((font) => font.status))).toContain('loaded');
  // The bracket is as high as what it contains.
  const heights = await page.locator('math').last().evaluate((math) => {
    const high = (element: Element) => element.getBoundingClientRect().height;
    return { bracket: high(math.querySelector('mo[fence]')!), letter: high(math.querySelector('mi')!) };
  });
  expect(heights.bracket).toBeGreaterThan(heights.letter * 2);
});

test('a diagram can be enlarged, and its source copied', async ({ page, world, ui }) => {
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await show(page, world, NOTES);
  await page.getByRole('button', { name: /^Enlarge Diagram: .*Start/ }).click();
  const large = page.locator('dialog.large-view');
  await expect(large.getByRole('heading', { name: 'Diagram' })).toBeFocused();
  await expect(large.locator('img')).toHaveJSProperty('complete', true);
  await check(page, `${ui}-figures-large`);
  await page.keyboard.press('Escape');
  await expect(large).toHaveCount(0);

  await page.getByRole('button', { name: 'Copy source' }).first().click();
  await expect(page.getByText('Source copied')).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(FLOW);
  await page.locator('.figure summary', { hasText: 'Source' }).first().click();
  await expect(page.locator('.figure pre').first()).toContainText('B -->|yes| C(Merge)');
  await check(page, `${ui}-figures-source`);
});

test('both versions of a diagram and a formula stand side by side', async ({ page, world, ui }) => {
  const repo = world.repo('notes');
  repo.write('notes.md', NOTES);
  repo.commit('docs: notes');
  repo.write('notes.md', NOTES.replace('C(Merge)', 'C(Merge now)').replace('mc^2', 'mc^3'));
  await open(page, world, [repo]);
  const changed = page.locator('.md-row[data-type="changed"]');
  await expect(changed).toHaveCount(2);
  await expect(changed.locator('[data-changed] math')).toHaveCount(2);
  await expect(changed.getByAltText(/Merge,/)).toBeVisible();
  await expect(changed.getByAltText(/Merge now/)).toBeVisible();
  // The drawings do not say what is different, but their source does.
  await expect(changed.locator('.figure mark')).toHaveText(/now/);
  await check(page, `${ui}-figures-both`);
});

test('the wiki follows while somebody types, without a gap', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('wiki/Home.md', `# Plan\n\n${block('mermaid', FLOW)}The sum is $a + b$.\n`);
  repo.commit('docs: plan');
  await page.setViewportSize({ width: 1800, height: 900 });
  await open(page, world, [repo]);
  await openView(page, 'Wiki');
  await expect(picture(page, /Merge/)).toBeVisible();
  await expect(page.locator('math')).toHaveCount(1);
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  const editor = page.getByRole('textbox', { name: 'Edit Home.md', exact: true });
  await expect(editor).toBeFocused();
  await expect(picture(page, /Merge/)).toBeVisible();

  // Looks at every frame whether something is missing.
  await page.evaluate(() => {
    const seen = window as unknown as { gaps: number };
    seen.gaps = 0;
    const look = () => {
      const image = document.querySelector<HTMLImageElement>('.wiki-page__text .figure img');
      if (!image?.naturalWidth || !document.querySelector('.wiki-page__text math')) seen.gaps++;
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  const write = async (text: string) => {
    await page.keyboard.press('Control+a');
    await page.keyboard.insertText(text);
  };
  await write(`# Plan\n\nA line above.\n\n${block('mermaid', FLOW.replace('Merge', 'Merge it'))}The sum is $a + b + c$.\n`);
  await expect(picture(page, /Merge it/)).toBeVisible();
  await expect(page.locator('math')).toContainText('c');
  expect(await page.evaluate(() => (window as unknown as { gaps: number }).gaps)).toBe(0);
  await settled(page);
  await check(page, `${ui}-figures-wiki`);

  await write(`# Plan\n\n${block('mermaid', 'flowchart LR\n  A --> [')}The sum is $a + b$.\n`);
  await expect(page.locator('.wiki-page__text .figure-note')).toContainText('line 2');
  await expect(page.locator('.wiki-page__text').getByText('The sum is')).toBeVisible();
});

test('the README on the page of GitHub shows them as well', async ({ page, world, outside, ui }) => {
  outside.hub.readme = NOTES;
  signedIn(world);
  const bare = hosted(world, 'shop');
  const repo = world.repo('shop');
  repo.write('menu.txt', 'one\n');
  repo.commit('feat: a menu');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/shop.git');
  repo.git('push', '-q', bare.path, 'main');
  repo.git('fetch', '-q', bare.path, 'main:refs/remotes/origin/main');
  await open(page, world, [repo]);
  await openView(page, 'GitHub');
  const home = page.getByRole('region', { name: 'README.md' });
  await expect(home.getByAltText(/Start, Ready\?/)).toBeVisible();
  await expect(home.locator('math')).toHaveCount(3);
  await check(page, `${ui}-figures-readme`);
});

test('the answer of a model keeps its source', async ({ page, world, model }) => {
  await show(page, world, 'Words.\n');
  await useModel(page, model);
  model.reply = `It is $a + b$.\n\n${block('mermaid', FLOW)}`;
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await page.getByLabel('Your question').fill('What is it?');
  await page.getByRole('button', { name: 'Send' }).click();
  const answer = page.locator('.answer');
  await expect(answer).toContainText('It is $a + b$.');
  await expect(answer.locator('pre')).toContainText('B -->|yes| C(Merge)');
  await expect(answer.locator('math, .figure')).toHaveCount(0);
});

test('a text cannot run anything, fetch anything or stop the page', async ({ page, world, ui }) => {
  const asked: string[] = [];
  const server = createServer((request, response) => {
    asked.push(request.url!);
    response.end();
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  const evil = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const outsiders = strangers(page);
  const loose = JSON.stringify({ securityLevel: 'loose', htmlLabels: true, themeCSS: `* { background: url(${evil}/css.png) }`, fontFamily: `x; } @import url(${evil}/import.css); a {` });
  await show(
    page,
    world,
    `# Plan\n\n${block('mermaid', `%%{init: ${loose}}%%\nflowchart LR\n  A@{ img: "${evil}/node.png", label: "Pic", w: 60, h: 60 } --> B["<img src=${evil}/label.png onerror=document.title='x'>"]\n  C["<script>document.title='x'</script>"] --> B\n  click B href "javascript:document.title='x'"`)}` +
      `$\\href{javascript:document.title='x'}{a}$ $\\includegraphics{${evil}/tex.png}$ $\\style{background:url(${evil}/style.png)}{b}$ $\\kern-900em c$ $\\rule{900em}{900em}$\n\n` +
      `${block('mermaid', `flowchart TD\n${Array.from({ length: 900 }, (_, at) => `n${at} --> n${at + 1}`).join('\n')}`)}` +
      `<span data-formula="line" onclick="document.title='x'">$d$</span>\n\nThe end.\n`,
  );
  await expect(picture(page, /Pic/)).toBeVisible();
  await expect(page.locator('.figure-note')).toHaveCount(4);
  await expect(page.locator('.md__page :is(script, iframe, object, style, foreignObject, [onclick], [onerror], a[href^="javascript"])')).toHaveCount(0);

  // Something this long is only drawn if somebody wants it, and the page goes on meanwhile.
  await page.getByRole('button', { name: 'Draw it' }).click();
  await expect(picture(page, /n0, n1, n2/)).toBeVisible();
  await expect(page.getByText('The end.')).toBeVisible();
  await picture(page, /Pic/).scrollIntoViewIfNeeded();
  await check(page, `${ui}-figures-hostile`);
  await expect(page).not.toHaveTitle('x');
  expect([...asked, ...outsiders]).toEqual([]);
  server.close();
});
