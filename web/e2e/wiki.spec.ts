import type { Page } from '@playwright/test';
import { check, movedMeanwhile } from './checks';
import { hosted } from './hub';
import { widths } from './phones';
import { agree, call, expect, open, openView, test, type World } from './world';

const editor = (page: Page, name: string) => page.getByRole('textbox', { name, exact: true });
const contents = (page: Page) => page.getByRole('tree', { name: 'Contents of the wiki' });
const line = (page: Page, name: string | RegExp) => contents(page).getByRole('treeitem', { name });

/** Types a new text, as a person would, into the editor of code. */
async function write(page: Page, name: string, text: string) {
  await expect(editor(page, name)).toBeFocused();
  await page.keyboard.press('Control+a');
  await page.keyboard.insertText(text);
}

test('writes a wiki in the project and commits nothing else', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('code.ts', 'one\n');
  repo.commit('first');
  repo.write('code.ts', 'two\n');
  repo.git('add', '--all');
  await page.setViewportSize({ width: 1800, height: 900 });
  await open(page, world, [repo]);
  await openView(page, 'Wiki');
  await expect(page.getByText('No pages yet', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Create the first page' }).click();
  await expect(page.getByRole('heading', { name: 'Home' }).first()).toBeVisible();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await write(page, 'Edit Home.md', '# Welcome\n\nSee [[Set up]] and [the web](https://example.com).\n\n<b onclick="x()">Bold</b>\n');
  // Both sides are visible, and the right one follows.
  await expect(page.locator('.wiki-page__edit').getByRole('heading', { name: 'Welcome' })).toBeVisible();
  await page.keyboard.press('Control+s');
  await expect(page.getByText('Saved', { exact: true })).toBeVisible();
  expect(repo.read('wiki/Home.md')).toContain('See [[Set up]]');

  // A link to a page that is missing offers to create it.
  await page.getByRole('link', { name: 'Set up' }).click();
  await expect(page.getByLabel('Name of the page')).toHaveValue('Set up');
  await page.getByRole('button', { name: 'Create page' }).click();
  await expect(line(page, /Set up/)).toBeVisible();
  await line(page, /Home/).click();
  await page.getByRole('link', { name: 'Set up' }).click();
  await expect(page.getByRole('button', { name: 'Rename' })).toBeVisible();

  await expect(page.getByText('2 changed files')).toBeVisible();
  await expect(page.getByLabel('Commit message')).toHaveValue('docs: update wiki (Home, Set-up)');
  await page.getByRole('button', { name: 'Commit the wiki' }).click();
  await agree(page, 'Commit the wiki');
  await expect(page.getByText('The wiki is committed')).toBeVisible();
  expect(repo.git('show', '--name-only', '--format=%s').split('\n')).toEqual(['docs: update wiki (Home, Set-up)', '', 'wiki/Home.md', 'wiki/Set-up.md']);
  expect(repo.git('diff', '--cached', '--name-only')).toBe('code.ts');

  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('“Set up” is deleted')).toBeVisible();
  await page.getByRole('button', { name: 'Undo' }).last().click();
  await expect(line(page, /Set up/)).toBeVisible();
  expect(repo.git('status', '--porcelain', 'wiki')).toBe('');
});

test('never replaces what somebody else wrote', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('wiki/Home.md', 'one\r\ntwo\r\n');
  repo.commit('first');
  await open(page, world, [repo]);
  await openView(page, 'Wiki');
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await write(page, 'Edit Home.md', 'one\nmine\n');
  repo.write('wiki/Home.md', 'one\r\ntheirs\r\n');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('Another program changed this file')).toBeVisible();
  expect(repo.read('wiki/Home.md')).toBe('one\r\ntheirs\r\n');
  // Leaving does not throw anything away either.
  await openView(page, 'Changes');
  await openView(page, 'Wiki');
  await expect(editor(page, 'Edit Home.md')).toContainText('mine');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await page.getByRole('button', { name: 'Keep my text and replace theirs on saving' }).click();
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('Saved', { exact: true })).toBeVisible();
  expect(repo.read('wiki/Home.md')).toBe('one\r\nmine\r\n');
});

/** A wiki on GitHub with the list of contents its authors wrote. */
async function onGitHub(page: Page, world: World) {
  const bare = hosted(world, 'shop.wiki');
  const web = world.repo('web');
  web.write('Home.md', '# Shop\n\nStart with [the installation](Linux-Setup#step-two).\n\n| Port | Use |\n| --- | --- |\n| 80 | Web |\n');
  web.write('Linux-Setup.md', '# Linux\n\n## Step one\n\nText.\n\n## Step two\n\nMore text.\n');
  web.write('notes.html', '<html><head><style>body{display:none}</style></head><body><h1>Notes</h1><script>document.title="x"</script><p style="color:red">Plain</p></body></html>');
  web.write(
    '_Sidebar.md',
    '**[Home](Home)**\n\n**Start**\n\n- [Linux](Linux-Setup)\n- [Moving everything to another computer without losing a thing](Moving)\n\n**Use**\n\n- [The web](https://example.com)\n- [Start again](Home)\n',
  );
  web.write('_Footer.md', 'Written by [Ann](Home)\n');
  web.commit('first');
  web.git('push', '-q', bare.path, 'main');
  const repo = world.repo('shop');
  repo.write('a.txt', 'a\n');
  repo.commit('first');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/shop.git');
  await open(page, world, [repo]);
  await openView(page, 'Wiki');
  await page.getByRole('button', { name: 'GitHub', exact: true }).click();
  return bare;
}

test('reads and publishes the wiki of GitHub', async ({ page, world }) => {
  const bare = await onGitHub(page, world);
  await page.getByRole('button', { name: 'Get the wiki' }).click();
  await line(page, 'Linux').click();
  await expect(line(page, 'Linux')).toHaveAttribute('aria-current', 'page');
  await expect(page.getByRole('heading', { name: 'Step two' })).toBeVisible();
  await expect(page.getByText('Written by')).toBeVisible();
  // HTML is cleaned: no styles, no scripts.
  await expect(line(page, 'notes')).toHaveCount(0);
  await line(page, 'Other pages').click();
  await line(page, 'notes').click();
  await expect(page.getByText('Plain')).toBeVisible();
  await expect(page).toHaveTitle(/^shop - OwO!/);

  await line(page, 'Linux').click();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await write(page, 'Edit Linux-Setup.md', '# Linux\n\nShorter.\n');
  await page.keyboard.press('Control+s');
  await page.getByRole('button', { name: 'Commit and publish' }).click();
  await expect(page.getByRole('dialog')).toContainText('It is sent to GitHub right away.');
  await agree(page, 'Commit and publish');
  await expect(page.getByText('The wiki on GitHub is up to date')).toBeVisible();
  expect(bare.git('show', 'main:Linux-Setup.md')).toBe('# Linux\n\nShorter.');
});

test('folds the contents and remembers it', async ({ page, world, ui }) => {
  await onGitHub(page, world);
  await page.getByRole('button', { name: 'Get the wiki' }).click();
  // The names of the authors are the groups, not a text with links.
  await expect(contents(page).getByRole('treeitem')).toHaveText(['Home', 'Start', 'Linux', /^Moving everything/, 'Use', 'The web', 'Start again', 'Other pages']);
  await line(page, 'Linux').click();
  await line(page, 'Start').first().click();
  await expect(line(page, 'Linux')).toHaveCount(0);
  await expect(line(page, 'Start').first()).toHaveAttribute('aria-expanded', 'false');
  // What is open can still be found.
  await expect(line(page, 'Start').first().getByRole('img', { name: 'Holds the open page or one that changed' })).toBeVisible();
  await check(page, `${ui}-wiki-folded`);
  await page.reload();
  await openView(page, 'Wiki');
  await expect(line(page, 'Home')).toHaveAttribute('aria-selected', 'true');
  // Listed twice, but one is only in one place.
  await expect(contents(page).locator('[aria-selected=true]')).toHaveCount(1);
  await line(page, 'Start again').click();
  await expect(contents(page).locator('[aria-selected=true]')).toHaveText('Start again');
  await expect(line(page, 'Linux')).toHaveCount(0);

  // A link in a text leads there, and the contents follow.
  await page.getByRole('link', { name: 'the installation' }).click();
  await expect(line(page, 'Linux')).toHaveAttribute('aria-current', 'page');

  // Everything works with the keyboard.
  await line(page, 'Linux').focus();
  await page.keyboard.press('ArrowLeft');
  await expect(line(page, 'Start').first()).toBeFocused();
  await page.keyboard.press('ArrowLeft');
  await expect(line(page, 'Linux')).toHaveCount(0);
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(page.getByLabel('Name of the page')).toHaveValue('Moving');

  // The buttons stay beside the choice, however narrow it gets.
  for (const width of widths([1360, 1024, 390, 320])) {
    await page.setViewportSize({ width, height: 860 });
    if (width < 1024) await page.getByRole('button', { name: 'Back' }).click({ timeout: 1000 }).catch(() => undefined);
    const tops = await page.locator('.wiki-bar button, .wiki-bar a').evaluateAll((all) => all.map((one) => one.getBoundingClientRect()).map((box) => Math.round(box.top + box.height / 2)));
    expect(new Set(tops).size, `${width}: ${tops}`).toBe(1);
  }
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360 },
  { language: 'de', scheme: 'dark', width: 1024 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'zh-CN', scheme: 'light', width: 768 },
  { language: 'de', scheme: 'light', width: 320 },
] as const;

for (const { language, scheme, width } of LOOKS) {
  test(`the wiki looks right: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await onGitHub(page, world);
    const id = (await call(page, 'GET', '/projects')).projects[0].id;
    await call(page, 'POST', `/projects/${id}/wiki/sync`, { accepted: [] });
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language });
    await page.setViewportSize({ width, height: 860 });
    await page.reload();
    await openView(page, 'Wiki');
    await expect(page.locator('.toc')).toBeVisible();
    const name = `${ui}-wiki-${language}-${scheme}-${width}`;
    await check(page, `${name}-1`);
    await page.locator('.toc__row[aria-level="2"]').last().click();
    await expect(page.locator('.wiki-page__text')).toBeVisible();
    await check(page, `${name}-2-page`);
    await page.locator('.file-page__do button').first().click();
    await expect(page.locator('.code-editor')).toBeVisible();
    await page.waitForLoadState('networkidle');
    await check(page, `${name}-3-edit`);
  });
}

/** A wiki in a folder of the project, with links to what lies around it. */
async function besideTheCode(page: Page, world: World) {
  const repo = world.repo('shop');
  repo.write(
    'docs/wiki/Home.md',
    '# Welcome\n\nRead [the design](../DESIGN.md#how-it-is-built), [the code](../../src/main.ts) and [the plan](../PLAN.md). ' +
      'There is [a neighbour](../../../other.md), and later [[Set up]].\n\n![Drawing](../drawing.svg)\n',
  );
  repo.write('docs/wiki/_Sidebar.md', '- [Home](Home)\n- [Design](../DESIGN.md)\n- [Plan for the whole of next year](../PLAN.md)\n- [[Set up]]\n');
  repo.write('docs/DESIGN.md', `# Design\n\n${'Some words.\n\n'.repeat(80)}## How it is built\n\nWith care.\n\n${'More words.\n\n'.repeat(80)}`);
  repo.write('docs/drawing.svg', '<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80"><rect width="80" height="80" fill="teal"/></svg>\n');
  repo.write('src/main.ts', 'const total = 1;\n');
  repo.commit('docs: wiki');
  await open(page, world, [repo]);
  await openView(page, 'Wiki');
  return repo;
}

test('links to files around the wiki open them', async ({ page, world }) => {
  const repo = await besideTheCode(page, world);
  const text = page.locator('.wiki-page__text');
  // Only what somebody can still write in the wiki is offered as a new page.
  await expect(text.locator('[data-missing]')).toHaveText(['Set up']);
  await expect(text.getByRole('link')).toHaveText(['the design', 'the code', 'Set up']);
  // There is no such file, so nothing can be opened.
  await expect(text).toContainText('the plan file missing');
  await expect(text.getByText('the plan', { exact: true })).toHaveAttribute('title', '“docs/PLAN.md” is not among the files of this project');
  // Pictures lie there as well. Once one is drawn, it can be opened in large.
  await expect(text.getByRole('button', { name: 'Enlarge Drawing' })).toBeVisible();

  await text.getByRole('link', { name: 'the code' }).click();
  await expect(page.getByRole('heading', { name: 'src/main.ts' })).toBeVisible();
  await expect(page.locator('.code-editor')).toContainText('const total');
  await openView(page, 'Wiki');
  await text.getByRole('link', { name: 'the design' }).click();
  await expect(page.getByRole('heading', { name: 'docs/DESIGN.md' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'How it is built' })).toBeInViewport();

  // The contents lead there as well.
  await openView(page, 'Wiki');
  await expect(line(page, /^Plan/)).toHaveAttribute('aria-disabled', 'true');
  await line(page, 'Design').click();
  await expect(page.getByRole('heading', { name: 'docs/DESIGN.md' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Design', exact: true })).toBeInViewport();

  // Once somebody wrote it, it is a link like the others.
  await openView(page, 'Wiki');
  repo.write('docs/PLAN.md', '# Plan\n');
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await text.getByRole('link', { name: 'the plan' }).click();
  await expect(page.getByRole('heading', { name: 'docs/PLAN.md' })).toBeVisible();
});

for (const { language, scheme, width } of [
  { language: 'en', scheme: 'dark', width: 1360 },
  { language: 'zh-CN', scheme: 'light', width: 860 },
  { language: 'de', scheme: 'light', width: 320 },
  { language: 'de', scheme: 'dark', width: 320 },
] as const) {
  test(`links around the wiki look right: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await besideTheCode(page, world);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language });
    await page.setViewportSize({ width, height: 860 });
    await page.reload();
    await openView(page, 'Wiki');
    await expect(page.locator('.toc__note')).toBeVisible();
    await check(page, `${ui}-wiki-links-${language}-${scheme}-${width}-1`);
    await page.locator('.toc__row').first().click();
    await expect(page.locator('.wiki-page__text span[data-gone]')).toBeVisible();
    await check(page, `${ui}-wiki-links-${language}-${scheme}-${width}-2-page`);
  });
}

test('looking again at a page draws nothing twice', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('wiki/Home.md', '# Welcome\n\nSee [[Setup]] and [the code](../src/a.ts).\n\n![Plan](plan.svg)\n\n```js\nconst a = 1;\n```\n');
  repo.write('wiki/Setup.md', '# Setup\n');
  repo.write('src/a.ts', 'const a = 1;\n');
  repo.write('wiki/_Footer.md', 'Back to [[Home]]\n');
  repo.write('wiki/plan.svg', '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40"/></svg>\n');
  repo.commit('docs: wiki');
  await open(page, world, [repo]);
  await openView(page, 'Wiki');
  await expect(page.getByRole('img', { name: 'Plan' })).toBeVisible();
  await expect(page.locator('.prose-text .code-keyword')).toBeVisible();
  await expect(page.getByText('Back to')).toBeVisible();
  expect(await movedMeanwhile(page, page.locator('.prose-text').first(), '/wiki?')).toBe(0);
  // A file that no link leads to changes nothing here either.
  repo.write('src/b.ts', 'const b = 2;\n');
  expect(await movedMeanwhile(page, page.locator('.prose-text').first(), '/files')).toBe(0);
});
