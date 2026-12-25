import type { Page } from '@playwright/test';
import { check } from './checks';
import { agree, expect, open, openView, speak, test, type World } from './world';

const list = (page: Page, name = 'Not staged') => page.getByRole('list', { name, exact: true });
const tree = (page: Page, name = 'Not staged') => page.getByRole('tree', { name, exact: true });
const row = (page: Page, name: string | RegExp, part = 'Not staged') => tree(page, part).getByRole('treeitem', { name });
const part = (page: Page, name: string) => page.getByRole('button', { name: new RegExp(`^${name} \\d`) });
const folders = (page: Page) => page.getByRole('button', { name: 'Folders', exact: true }).click();
const names = (page: Page, name?: string) =>
  tree(page, name).getByRole('treeitem').evaluateAll((rows) => rows.map((each) => each.querySelector('.tree-row__name')!.textContent));

/** Five files that are not staged, in several folders, and one that is. */
function shop(world: World, name = 'shop') {
  const repo = world.repo(name);
  for (const file of ['src/main/App.java', 'src/main/util/Text.java', 'src/main/util/List.java', 'docs/guide.md', 'README.md']) repo.write(file, 'old\n');
  repo.commit('feat: start');
  repo.write('docs/guide.md', 'staged\n');
  repo.git('add', 'docs/guide.md');
  for (const file of ['src/main/App.java', 'src/main/util/Text.java', 'src/main/util/List.java', 'README.md']) repo.write(file, `new ${file}\n`);
  repo.write('src/main/util/Fresh.java', 'fresh\n');
  return repo;
}

test('each part of the changes can be folded, and every project remembers it', async ({ page, world }) => {
  const repo = shop(world);
  const other = shop(world, 'other');
  await open(page, world, [repo, other]);
  await list(page).getByRole('button', { name: /App\.java/ }).first().click();
  await expect(page.getByText('new src/main/App.java')).toBeVisible();
  await expect(part(page, 'Not staged')).toHaveText('Not staged 5');
  await part(page, 'Not staged').click();
  await expect(list(page)).toHaveCount(0);
  await expect(part(page, 'Not staged')).toHaveAttribute('aria-expanded', 'false');
  // What is chosen in there can still be seen, and the head says that it is there.
  await expect(part(page, 'Not staged')).toHaveAttribute('aria-current', 'true');
  await expect(part(page, 'Staged')).not.toHaveAttribute('aria-current', 'true');
  await expect(page.getByText('new src/main/App.java')).toBeVisible();
  await expect(list(page, 'Staged').getByRole('listitem')).toHaveCount(1);

  await page.reload();
  await expect(part(page, 'Not staged')).toHaveAttribute('aria-expanded', 'false');
  await page.getByRole('navigation').getByRole('button', { name: /^other/ }).click();
  await expect(list(page).getByRole('listitem')).toHaveCount(5);
  await page.getByRole('navigation').getByRole('button', { name: /^shop/ }).click();
  await expect(part(page, 'Not staged')).toHaveAttribute('aria-expanded', 'false');

  // The button for all files works without unfolding them.
  await page.getByRole('button', { name: 'Stage all', exact: true }).click();
  await expect(list(page, 'Staged').getByRole('listitem')).toHaveCount(6);
  await expect(part(page, 'Not staged')).toHaveText('Not staged 0');
  await page.getByRole('button', { name: 'Unstage all' }).click();
  await expect(part(page, 'Not staged')).toHaveText('Not staged 6');
  await expect(part(page, 'Not staged')).toHaveAttribute('aria-expanded', 'false');
});

test('one switch shows both parts in folders, apart from the history', async ({ page, world }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await folders(page);
  expect(await names(page)).toEqual(['src/main', 'util', 'Fresh.java', 'List.java', 'Text.java', 'App.java', 'README.md']);
  expect(await names(page, 'Staged')).toEqual(['docs', 'guide.md']);
  await expect(row(page, /^src\/main/).getByRole('img', { name: '4 changed files' })).toBeVisible();

  // The buttons and the menu of a file are the same as in the list.
  await expect(row(page, /App\.java/).getByRole('button', { name: 'Discard changes in src/main/App.java' })).toBeVisible();
  await row(page, /README\.md/).click({ button: 'right' });
  for (const name of ['Stage', 'History of this file', 'Copy path', 'Discard changes']) await expect(page.getByRole('menuitem', { name, exact: true })).toBeVisible();
  await page.keyboard.press('Escape');
  await row(page, /App\.java/).click();
  await expect(page.getByText('new src/main/App.java')).toBeVisible();
  await expect(row(page, /App\.java/)).toHaveAttribute('aria-selected', 'true');

  // A folded folder shows that the chosen file is in it.
  await row(page, /^src\/main/).click();
  expect(await names(page)).toEqual(['src/main', 'README.md']);
  await expect(row(page, /^src\/main/)).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByText('new src/main/App.java')).toBeVisible();
  await row(page, /README\.md/).getByRole('button', { name: 'Stage README.md' }).click();
  await expect(row(page, /README\.md/, 'Staged')).toBeVisible();
  // Nothing unfolded because of that, nor after coming back.
  expect(await names(page)).toEqual(['src/main']);
  await openView(page, 'History');
  await expect(page.getByRole('list', { name: 'Files in this commit' })).toBeVisible();
  await openView(page, 'Changes');
  expect(await names(page)).toEqual(['src/main']);
  await page.getByRole('button', { name: 'Fold all folders' }).last().click();
  expect(await names(page, 'Staged')).toEqual(['docs', 'README.md']);
  await page.getByRole('button', { name: 'Unfold all folders' }).click();
  expect(await names(page)).toHaveLength(6);
});

test('a whole folder is staged, unstaged and discarded', async ({ page, world }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await folders(page);
  await row(page, /^util/).getByRole('button', { name: 'Stage everything in src/main/util' }).click();
  await expect(row(page, /^src\/main\/util/, 'Staged')).toBeVisible();
  expect(repo.git('diff', '--cached', '--name-only').split('\n')).toEqual(['docs/guide.md', 'src/main/util/Fresh.java', 'src/main/util/List.java', 'src/main/util/Text.java']);
  await row(page, /^src\/main\/util/, 'Staged').getByRole('button', { name: 'Unstage everything in src/main/util' }).click();
  await expect(row(page, /^util/)).toBeVisible();
  expect(repo.git('diff', '--cached', '--name-only')).toBe('docs/guide.md');

  // Discarding asks first, and says which files. The button to cancel has the focus.
  await row(page, /^util/).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Discard changes' }).click();
  const question = page.getByRole('dialog');
  await expect(question).toContainText('Discard the changes in 3 files?');
  for (const file of ['Fresh.java', 'List.java', 'Text.java']) await expect(question).toContainText(`src/main/util/${file}`);
  await expect(question).not.toContainText('App.java');
  await expect(question.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await question.getByRole('button', { name: 'Cancel' }).click();
  expect(repo.read('src/main/util/List.java')).toBe('new src/main/util/List.java\n');
  await row(page, /^util/).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Discard changes' }).click();
  await agree(page, 'Discard changes');
  await expect(row(page, /^util/)).toHaveCount(0);
  expect(repo.read('src/main/util/List.java')).toBe('old\n');
  expect(repo.read('src/main/App.java')).toBe('new src/main/App.java\n');
});

test('the keyboard reaches the buttons, and goes on after a file has left', async ({ page, world }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await folders(page);
  await row(page, /List\.java/).click();
  await expect(row(page, /List\.java/)).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(page.getByRole('button', { name: 'Discard changes in src/main/util/List.java' })).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(row(page, /List\.java/, 'Staged')).toBeVisible();
  // The one that took its place.
  await expect(row(page, /Text\.java/)).toBeFocused();
  await page.keyboard.press('ArrowUp');
  await expect(row(page, /Fresh\.java/)).toBeFocused();
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('ArrowLeft');
  await expect(row(page, /^util/)).toHaveAttribute('aria-expanded', 'false');
  // From there, with one press of Tab, the button for the whole folder.
  await page.keyboard.press('Tab');
  await expect(page.getByRole('button', { name: 'Stage everything in src/main/util', exact: true })).toBeFocused();
});

test('says how many files are in conflict, and in which folder', async ({ page, world }) => {
  const repo = world.repo('shop');
  for (const file of ['src/a.txt', 'src/deep/b.txt']) repo.write(file, 'old\n');
  repo.commit('feat: start');
  repo.git('checkout', '-q', '-b', 'other');
  repo.write('src/a.txt', 'theirs\n');
  repo.commit('feat: theirs');
  repo.git('checkout', '-q', 'main');
  repo.write('src/a.txt', 'ours\n');
  repo.commit('feat: ours');
  expect(() => repo.git('merge', 'other')).toThrow();
  repo.write('src/deep/b.txt', 'new\n');
  repo.write('src/c.txt', 'new\n');
  await open(page, world, [repo]);
  await openView(page, 'Changes');
  await folders(page);
  await expect(row(page, /^src/)).toContainText('1 conflict');
  await expect(row(page, /^deep/)).not.toContainText('conflict');
  await part(page, 'Not staged').click();
  await expect(page.locator('.change-part__head').first()).toContainText('1 conflict');
});

test('hundreds of files stay quick, and the message for the commit stays in sight', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('README.md', 'x\n');
  repo.commit('feat: start');
  for (let at = 0; at < 500; at++) repo.write(`bulk/part-${at % 10}/${String(at).padStart(3, '0')}.txt`, `${at}\n`);
  await open(page, world, [repo]);
  await expect(list(page).getByRole('listitem')).toHaveCount(500);
  const message = page.getByRole('textbox', { name: 'Commit message' });
  await expect(message).toBeInViewport({ ratio: 1 });
  /** From the click until the next picture is on the screen. */
  const took = (name: string) =>
    page.evaluate(async (wanted) => {
      const button = [...document.querySelectorAll('.change-head button')].find((one) => (one.getAttribute('aria-label') ?? one.textContent) === wanted) as HTMLElement;
      const start = performance.now();
      button.click();
      await new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
      return performance.now() - start;
    }, name);
  const times = [await took('Folders'), await took('Fold all folders'), await took('Unfold all folders'), await took('List'), await took('Folders')];
  expect(Math.max(...times)).toBeLessThan(1000);
  await expect(tree(page).getByRole('treeitem').first()).toBeVisible();

  // In the middle of the list, staging a file moves nothing.
  const file = row(page, /255\.txt/);
  await file.scrollIntoViewIfNeeded();
  const top = async () => (await row(page, /265\.txt/).boundingBox())!.y;
  const before = await top();
  await file.getByRole('button', { name: /^Stage/ }).click();
  await expect(part(page, 'Not staged')).toHaveText('Not staged 499');
  await expect(row(page, /255\.txt/, 'Staged')).toHaveCount(1);
  expect(Math.abs((await top()) - before)).toBeLessThan(60);
  await expect(message).toBeInViewport({ ratio: 1 });
});

for (const [language, width, scheme] of [
  ['en', 1360, 'light'],
  ['de', 1360, 'dark'],
  ['zh-CN', 860, 'dark'],
  ['de', 860, 'light'],
  ['de', 320, 'light'],
  ['zh-CN', 320, 'dark'],
] as const) {
  test(`folded and in folders, the changes look right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    const repo = shop(world);
    repo.write('a-folder-with-a-very-long-name/another-one-that-does-not-fit-either/the-file-with-a-long-name.md', 'x\n');
    repo.write('a-folder-with-a-very-long-name/short.md', 'x\n');
    await page.emulateMedia({ colorScheme: scheme });
    await open(page, world, [repo]);
    await speak(page, language);
    await page.setViewportSize({ width, height: 860 });
    const words = { en: 'Folders', 'zh-CN': '文件夹', de: 'Ordner' };
    const name = `${ui}-changes-${language}-${scheme}-${width}`;
    await check(page, `${name}-list`);
    await page.getByRole('button', { name: words[language], exact: true }).click();
    await expect(page.getByRole('treeitem').first()).toBeVisible();
    await check(page, `${name}-folders`);
    // The name of a part and its number stay on one line. German with a wide font needs a second one for the button.
    const [title, button] = await Promise.all(['.change-part__fold', '.change-part__head > button'].map((one) => page.locator(one).first().boundingBox()));
    expect(title!.height).toBeLessThan(40);
    if (width > 320 && language !== 'de') expect(button!.y).toBeLessThan(title!.y + title!.height);
    await page.getByRole('treeitem').first().click();
    await page.locator('.change-part__fold').last().click();
    await check(page, `${name}-folded`);
  });
}
