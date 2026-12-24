import type { Page } from '@playwright/test';
import { check, movedMeanwhile } from './checks';
import { hosted } from './hub';
import { call, expect, open, openView, test, type World } from './world';

const editor = (page: Page, name: string) => page.getByRole('textbox', { name, exact: true });
const pages = (page: Page) => page.getByRole('list', { name: 'Pages' });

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
  await expect(pages(page).getByRole('button', { name: /Set up/ })).toBeVisible();
  await pages(page).getByRole('button', { name: /Home/ }).click();
  await page.getByRole('link', { name: 'Set up' }).click();
  await expect(page.getByRole('button', { name: 'Rename' })).toBeVisible();

  await expect(page.getByText('2 changed files')).toBeVisible();
  await expect(page.getByLabel('Commit message')).toHaveValue('docs: update wiki (Home, Set-up)');
  await page.getByRole('button', { name: 'Commit the wiki' }).click();
  await expect(page.getByText('The wiki is committed')).toBeVisible();
  expect(repo.git('show', '--name-only', '--format=%s').split('\n')).toEqual(['docs: update wiki (Home, Set-up)', '', 'wiki/Home.md', 'wiki/Set-up.md']);
  expect(repo.git('diff', '--cached', '--name-only')).toBe('code.ts');

  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('“Set up” is deleted')).toBeVisible();
  await page.getByRole('button', { name: 'Undo' }).last().click();
  await expect(pages(page).getByRole('button', { name: /Set up/ })).toBeVisible();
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
  web.write('_Sidebar.md', '**Start**\n\n- [Home](Home)\n- [Linux](Linux-Setup)\n');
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
  const contents = page.getByRole('navigation', { name: 'Contents of the wiki' });
  await contents.getByRole('link', { name: 'Linux' }).click();
  await expect(page.getByRole('heading', { name: 'Step two' })).toBeVisible();
  await expect(page.getByText('Written by')).toBeVisible();
  // HTML is cleaned: no styles, no scripts.
  await page.getByText('All 3 pages').click();
  await pages(page).getByRole('button', { name: /notes/ }).click();
  await expect(page.getByText('Plain')).toBeVisible();
  await expect(page).toHaveTitle(/^shop - OwO!/);

  await contents.getByRole('link', { name: 'Linux' }).click();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await write(page, 'Edit Linux-Setup.md', '# Linux\n\nShorter.\n');
  await page.keyboard.press('Control+s');
  await page.getByRole('button', { name: 'Commit and publish' }).click();
  await expect(page.getByText('The wiki on GitHub is up to date')).toBeVisible();
  expect(bare.git('show', 'main:Linux-Setup.md')).toBe('# Linux\n\nShorter.');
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
    await call(page, 'POST', `/projects/${id}/wiki/sync`);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language });
    await page.setViewportSize({ width, height: 860 });
    await page.reload();
    await openView(page, 'Wiki');
    await expect(page.locator('.wiki-contents')).toBeVisible();
    const name = `${ui}-wiki-${language}-${scheme}-${width}`;
    await check(page, `${name}-1`);
    await page.locator('.wiki-contents a').last().click();
    await expect(page.locator('.wiki-page__text')).toBeVisible();
    await check(page, `${name}-2-page`);
    await page.locator('.file-page__do button').first().click();
    await expect(page.locator('.code-editor')).toBeVisible();
    await page.waitForLoadState('networkidle');
    await check(page, `${name}-3-edit`);
  });
}

test('looking again at a page draws nothing twice', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('wiki/Home.md', '# Welcome\n\nSee [[Setup]].\n\n![Plan](plan.svg)\n\n```js\nconst a = 1;\n```\n');
  repo.write('wiki/Setup.md', '# Setup\n');
  repo.write('wiki/_Footer.md', 'Back to [[Home]]\n');
  repo.write('wiki/plan.svg', '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40"/></svg>\n');
  repo.commit('docs: wiki');
  await open(page, world, [repo]);
  await openView(page, 'Wiki');
  await expect(page.getByRole('img', { name: 'Plan' })).toBeVisible();
  await expect(page.locator('.prose-text .code-keyword')).toBeVisible();
  await expect(page.getByText('Back to')).toBeVisible();
  expect(await movedMeanwhile(page, page.locator('.prose-text').first(), '/wiki?')).toBe(0);
});
