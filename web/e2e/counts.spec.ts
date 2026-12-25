import type { Locator, Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, open, openView, sync, test, type Repo } from './world';

/** The numbers in the switch above the history. */

const part = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const commits = (page: Page) => page.getByRole('list', { name: 'History' }).getByRole('listitem');

function commitBy(repo: Repo, name: string, file: string) {
  repo.write(file, `${name}\n`);
  repo.git('add', '--all');
  repo.git('-c', `user.name=${name}`, '-c', `user.email=${name}@example.com`, 'commit', '-q', '-m', `feat: ${file}`);
}

test('the switch of the history says how much there is', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  commitBy(repo, 'Ann', 'a.txt');
  const remote = `${world.folder}/shop.git`;
  repo.git('clone', '-q', '--bare', '.', remote);
  repo.git('remote', 'add', 'origin', remote);
  commitBy(repo, 'Bob', 'theirs.txt');
  repo.git('push', '-q', 'origin', 'main');
  repo.git('update-ref', '-d', 'refs/remotes/origin/main');
  repo.git('reset', '-q', '--hard', 'HEAD~1');
  repo.git('switch', '-q', '-c', 'side');
  commitBy(repo, 'Cem', 'side.txt');
  repo.git('switch', '-q', 'main');
  commitBy(repo, 'Ann', 'b.txt');
  await open(page, world, [repo]);
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), fetch_minutes: 0 });
  await openView(page, 'History');

  // The numbers fit the lists, with all branches and with one.
  await expect(commits(page)).toHaveCount(3);
  await expect(part(page, 'Commits, 3 in total')).toHaveText(/^Commits 3/);
  await page.getByLabel('All branches').uncheck();
  await expect(part(page, 'Commits, 2 in total')).toBeVisible();
  await expect(commits(page)).toHaveCount(2);
  await part(page, 'Contributors, 1 in total').click();
  await expect(page.locator('.person')).toHaveCount(1);
  // The other part keeps its range meanwhile.
  await part(page, 'Commits, 2 in total').click();
  await page.getByLabel('All branches').check();

  // A search is about the list only.
  await page.getByRole('searchbox', { name: 'Search commit messages' }).fill('side');
  await expect(commits(page)).toHaveCount(1);
  await expect(part(page, 'Commits, 3 in total')).toBeVisible();
  await page.getByRole('searchbox', { name: 'Search commit messages' }).fill('');

  // Something is fetched, although the current branch stays where it is.
  await sync(page, ui, 'Fetch');
  await expect(part(page, 'Commits, 4 in total')).toBeVisible();
  await expect(commits(page)).toHaveCount(4);
  // A new commit, and another branch.
  commitBy(repo, 'Dan', 'd.txt');
  await expect(part(page, 'Commits, 5 in total')).toBeVisible();
  await part(page, 'Contributors, 2 in total').click();
  await expect(page.locator('.person')).toHaveCount(2);
  repo.git('switch', '-q', '--detach', 'HEAD~2');
  await expect(part(page, 'Contributors, 1 in total')).toBeVisible();
});

test('what is not known gets no number', async ({ page, world, ui }) => {
  const repo = world.repo('new');
  const whole = world.repo('whole');
  for (const file of ['a.txt', 'b.txt', 'c.txt']) commitBy(whole, 'Ann', file);
  whole.git('clone', '-q', '--depth=2', `file://${whole.path}`, `${world.projects}/part`);
  await open(page, world, [repo]);
  await openView(page, 'History');
  await expect(page.getByText('No commits yet')).toBeVisible();
  await expect(part(page, 'Commits')).toBeVisible();
  await expect(part(page, 'Contributors')).toBeVisible();

  // Counting takes long and then fails. The list does not wait for it.
  let fail = () => {};
  const failed = new Promise<void>((resolve) => (fail = resolve));
  await page.route('**/commit-count?*', async (route) => {
    await failed;
    await route.fulfill({ status: 500, json: { code: '10001_unexpected' } });
  });
  commitBy(repo, 'Ann', 'a.txt');
  await expect(commits(page)).toHaveCount(1);
  await expect(part(page, 'Commits')).toBeVisible();
  const answer = page.waitForResponse('**/commit-count?*');
  fail();
  await answer;
  await expect(part(page, 'Commits')).toBeVisible();
  await page.unroute('**/commit-count?*');

  // The rest of this history is somewhere else.
  await call(page, 'POST', '/projects', { paths: [`${world.projects}/part`] });
  await page.reload();
  await page.getByRole('button', { name: /^part/ }).first().click();
  await openView(page, 'History');
  const switched = part(page, 'Commits, at least 2');
  await expect(switched).toHaveText(/^Commits ≥ 2/);
  await expect(switched.locator('[title]')).toHaveAttribute('title', /shallow clone/);
  await expect(part(page, 'Contributors, at least 1')).toBeVisible();
  await check(page, `${ui}-counts-shallow`);
});

/** How many lines the word and its number take, for each part of the switch. */
const linesOf = (buttons: Locator) =>
  buttons.evaluateAll((all) =>
    all.map((button) => {
      const pieces = [...button.querySelector('.counted > [aria-hidden]')!.getClientRects()];
      return new Set(pieces.filter((piece) => piece.width).map((piece) => Math.round(piece.top))).size;
    }),
  );

/** The parts are beside each other, each on one line. */
async function oneLine(buttons: Locator) {
  expect(await linesOf(buttons)).toEqual([1, 1]);
  const tops = await buttons.evaluateAll((all) => all.map((button) => button.getBoundingClientRect().top));
  expect(tops[0]).toBe(tops[1]);
}

const LOOKS = [
  { language: 'zh-CN', scheme: 'light', width: 1360, shown: '128,400' },
  { language: 'en', scheme: 'dark', width: 1360, shown: '128,400' },
  { language: 'de', scheme: 'light', width: 1360, shown: '128.400' },
  { language: 'en', scheme: 'light', width: 320, shown: '128.4K' },
  { language: 'zh-CN', scheme: 'dark', width: 320, shown: '12.8万' },
  // There is no short way to write thousands in German.
  { language: 'de', scheme: 'dark', width: 320, shown: '128.400' },
] as const;

for (const { language, scheme, width, shown } of LOOKS) {
  test(`large numbers fit: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui }) => {
    const repo = world.repo('shop');
    for (const name of ['Ann', 'Bob', 'Cem']) commitBy(repo, name, `${name}.txt`);
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width, height: 860 });
    await page.route('**/commit-count?*', (route) => route.fulfill({ json: { commits: 128_400, shallow: false } }));
    await open(page, world, [repo]);
    await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), language });
    await page.reload();
    await expect(page.locator('html')).toHaveAttribute('lang', language);
    await page.locator('[data-tour~="view-history"]:visible').first().click();
    const buttons = page.locator('.history-switch button');
    const numbers = page.locator('.counted__number').filter({ visible: true });
    await expect(numbers).toHaveText([shown, '3']);
    await oneLine(buttons);
    const name = `${ui}-counts-${language}-${scheme}-${width}`;
    await check(page, name);
    await buttons.last().click();
    await expect(page.locator('.person')).toHaveCount(3);
    await oneLine(buttons);
    await check(page, `${name}-people`);
    await buttons.first().click();
    // The numbers get short by the size of the letters, and not only on phones.
    await page.evaluate(() => (document.documentElement.style.fontSize = '200%'));
    if (language === 'en') await expect(numbers.first()).toHaveText('128.4K');
    expect(await linesOf(buttons)).toEqual([1, 1]);
    // Below the switch, the search field of the glass interface is too wide then, see docs/TODO.md.
    if (ui === 'classic' || width > 320) await check(page, `${name}-large`);
  });
}
