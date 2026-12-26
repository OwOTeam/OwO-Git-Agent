import type { Page } from '@playwright/test';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { check, settled } from './checks';
import { hosted, signedIn } from './hub';
import { test } from './outside';
import { widths } from './phones';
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

test('a wide diagram shrinks as long as one can read it, then it is moved', async ({ page, world, ui }) => {
  // Wide enough to be moved in a narrow window that is no phone, too.
  const wide = `${FLOW}\n  C --> E[Test it] --> F[Write it down] --> G(Publish it)`;
  await show(page, world, `# Plan\n\n${block('mermaid', wide)}`);
  const sight = page.locator('.figure .sight');
  for (const width of widths([1800, 1360, 640, 320])) {
    await page.setViewportSize({ width, height: 860 });
    // A narrow window of the glass interface goes back to the list, once.
    if (ui === 'glass' && width === 640) await page.getByRole('button', { name: /notes\.md$/ }).first().click();
    await page.mouse.move(0, 0);
    await sight.scrollIntoViewIfNeeded();
    await settled(page);
    const { full, shown, place } = await sight.evaluate((area) => {
      const image = area.querySelector('img')!;
      return { full: image.naturalWidth, shown: image.getBoundingClientRect().width, place: area.clientWidth };
    });
    // Its letters are 14 pixels high, and 11 are enough.
    expect(Math.abs(shown - Math.max((full * 11) / 14, Math.min(full, place)))).toBeLessThan(2);
    if (shown > place + 1) await expect(sight).toHaveAttribute('data-after');
    else await expect(sight).not.toHaveAttribute('data-after');
    await check(page, `${ui}-figures-wide-${width}`);
  }
  // At its end there is nothing more to the right, but something to the left.
  await sight.evaluate((area) => area.scrollTo(area.scrollWidth, 0));
  await expect(sight).toHaveAttribute('data-before');
  await expect(sight).not.toHaveAttribute('data-after');
});

test('the areas of a sequence can be read in the dark', async ({ page, world, ui }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  const areas = `sequenceDiagram
  box rgb(200,240,255) Team
  participant A
  participant B
  end
  rect rgb(191, 223, 255)
  A->>B: On light blue
  end
  rect rgba(255, 255, 0, .4)
  B-->>A: On yellow
  end`;
  await show(page, world, `# Plan\n\n${block('mermaid', areas)}`);
  await expect(picture(page, /On light blue/)).toBeVisible();
  await check(page, `${ui}-figures-areas-dark`);
});

test('formulas that stand for a million parts do not stop the page', async ({ page, world }) => {
  const parts = `\\def\\a{${'x+'.repeat(20)}}`;
  const many = Array.from({ length: 200 }, (_, at) => `$${parts}${'\\a'.repeat(28)}${at}$`).join(' and ');
  await show(page, world, `Before $${parts}${'\\a'.repeat(500)} x$ after.\n\n${many}\n`);
  await page.evaluate(() => {
    const seen = window as unknown as { longest: number };
    seen.longest = 0;
    let last = performance.now();
    const look = () => {
      const now = performance.now();
      seen.longest = Math.max(seen.longest, now - last);
      last = now;
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  // How long it takes depends on the computer. What counts is the last line: the page never stands still.
  await expect(page.getByText('This formula is too large to be shown.')).toBeVisible({ timeout: 30_000 });
  await expect(page.getByText('There are too many formulas on this page.')).toHaveCount(1, { timeout: 30_000 });
  await page.getByRole('button', { name: 'Source', exact: true }).click();
  await expect(page.locator('math')).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { longest: number }).longest)).toBeLessThan(3_000);
});

test('offers to reload the window if the part that draws is gone', async ({ page, world, ui }) => {
  // So it is after an update: the files have other names by then.
  const drawing = /(formula|diagram)Worker/;
  await page.route(drawing, (route) => route.abort());
  await show(page, world, `The sum is $a + b$ and $c$.\n\n${block('mermaid', FLOW)}`);
  const figure = page.locator('.figure');
  await expect(figure.getByRole('button', { name: 'Reload the window' })).toBeVisible({ timeout: 20_000 });
  await expect(figure.locator('pre')).toContainText('A[Start]');
  await expect(page.getByText('$a + b$')).toBeVisible();
  // Said once, however many formulas there are.
  const message = page.locator('.toast, .notice').filter({ hasText: 'The part that shows formulas did not load.' });
  await expect(message).toHaveCount(1);
  await check(page, `${ui}-figures-missing`);
  await page.unroute(drawing);
  await message.getByRole('button', { name: 'Reload the window' }).click();
  await expect(page.locator('math')).toHaveCount(2);
  await expect(picture(page, /Start/)).toBeVisible();
});
