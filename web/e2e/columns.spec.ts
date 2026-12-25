import type { Locator, Page } from '@playwright/test';
import { check } from './checks';
import { talk } from './talks';
import { call, expect, open, openView, test, useModel, type World } from './world';

const lane = (page: Page, name: string) => page.getByRole('region', { name, exact: true });
const card = (place: Locator, title: string) => place.getByRole('listitem').filter({ hasText: title });

const LIST = [
  '# To do',
  '',
  '- [ ] Export as a spreadsheet',
  '- [ ] [review-api] Paging',
  '- [x] Sort by name',
  '- [x] **Print a list**: on one page, without the menu',
  '- [x] Sign in with a key',
  '',
].join('\n');

function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('TODO.md', LIST);
  repo.commit('docs: list');
  talk(world, repo, 'a', {
    title: '[review-backend] User list',
    request: 'Sort the user list by last login',
    reply: 'Sorted.\n\n## Not done yet\n- Remember the chosen order\n',
  });
  talk(world, repo, 'b', { title: '[done-archived] Mail service', request: 'Send mails through a queue', reply: 'Done.' });
  return repo;
}

/** Holds a card above a part of the board without letting it go. */
async function hold(page: Page, held: Locator, above: Locator) {
  await held.scrollIntoViewIfNeeded();
  await held.hover();
  await page.mouse.down();
  const place = (await above.boundingBox())!;
  await page.mouse.move(place.x + place.width / 2, place.y + 20, { steps: 6 });
  // The first move only enters. The browser tells where it is with the next.
  await page.mouse.move(place.x + place.width / 2 + 4, place.y + 20);
}

test('work waits to be checked, and what is over goes into the archive', async ({ page, world, ui }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  const review = lane(page, 'To review');
  const archive = lane(page, 'Archive');
  await expect(card(review, 'User list')).toContainText('backend');
  await expect(card(review, 'Paging')).toBeVisible();

  // Checked and good.
  await card(review, 'User list').dragTo(lane(page, 'Done'));
  await expect(card(lane(page, 'Done'), 'User list')).toBeVisible();

  // The archive is folded up and says how much is in it.
  await expect(archive).toContainText('Archive 1');
  await expect(card(archive, 'Mail service')).toBeHidden();
  // It comes up a little as soon as a card is held, so its place is only known then.
  await hold(page, card(lane(page, 'Done'), 'User list'), archive);
  await archive.hover();
  await page.mouse.up();
  await expect(archive).toContainText('Archive 2');
  await expect(page.getByText('Put “User list” into the archive')).toBeVisible();
  await page.getByRole('button', { name: 'Undo' }).last().click();
  await expect(card(lane(page, 'Done'), 'User list')).toBeVisible();

  // The same from the menu.
  await card(lane(page, 'Done'), 'User list').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Move to “Archive”' }).click();
  await expect(archive).toContainText('Archive 2');

  // The conversation goes on: the card stays, and says so.
  talk(world, repo, 'a', {
    title: '[WIP-backend] User list',
    request: 'Sort the user list by last login',
    reply: 'Sorted the other way round, too.',
  });
  await page.getByRole('button', { name: 'Read again' }).click();
  await expect(archive).toContainText('1 with news');
  await archive.locator('summary').click();
  await expect(card(archive, 'User list')).toContainText('Something new');
  await check(page, `${ui}-columns-archive`);
  await card(archive, 'User list').dragTo(lane(page, 'In progress'));
  await expect(card(lane(page, 'In progress'), 'User list')).not.toContainText('Something new');
  await page.reload();
  await openView(page, 'Board');
  await expect(card(lane(page, 'In progress'), 'User list')).toBeVisible();
  await expect(archive).toContainText('Archive 1');
});

test('a card that cannot go somewhere says why', async ({ page, world, model, ui }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await useModel(page, model);
  await page.reload();
  await openView(page, 'Board');
  const waiting = lane(page, 'To be sorted');
  // The place shows as soon as there is a plan in a file.
  await expect(waiting).toBeVisible();
  await page.getByRole('textbox', { name: 'Note an idea' }).fill('By hand');
  await page.keyboard.press('Enter');
  const cases: [Locator, string][] = [
    [card(lane(page, 'To review'), 'User list'), 'An AI conversation cannot go here'],
    [card(lane(page, 'Ideas'), 'Remember the chosen order'), 'What a conversation left open cannot go here'],
    [card(lane(page, 'Ideas'), 'By hand'), 'Your own notes cannot go here'],
    [card(lane(page, 'Done'), 'things done'), 'They can only go to “Done” or “Archive”'],
  ];
  for (const [held, reason] of cases) {
    await expect(held).toBeVisible();
    await hold(page, held, waiting);
    await expect(waiting).toContainText(reason);
    await page.mouse.up();
    await expect(waiting).not.toContainText(reason);
    await expect(held).toBeVisible();
  }
  model.reply = JSON.stringify({
    overview: 'Nearly done.',
    cards: [{ title: 'Finish the user list', note: 'Remember the order.', stage: 'planned', conversations: [1], replaces: [1] }],
  });
  await page.getByRole('button', { name: 'Tidy up with AI' }).click();
  const written = card(lane(page, 'Planned'), 'Finish the user list');
  await expect(written).toBeVisible();
  // While a card is held, the archive lies above the lower edge. No card should be half under it.
  await page.setViewportSize({ width: 1280, height: 1400 });
  await hold(page, written, waiting);
  await expect(waiting).toContainText('A card written by AI cannot go here');
  await check(page, `${ui}-columns-refused`);
  await page.mouse.up();
  await expect(written).toBeVisible();
});

test('what was ticked long ago is one card', async ({ page, world, ui }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  const done = lane(page, 'Done');
  const old = card(done, 'things done');
  await expect(old).toContainText('TODO.md');
  await expect(old).toContainText('3 things done');
  await expect(card(done, 'Sort by name')).toHaveCount(0);
  await old.getByRole('button').click();
  const details = page.getByRole('dialog');
  await expect(details).toContainText('Print a list');
  await expect(details).toContainText('on one page, without the menu');
  await expect(details.getByLabel('Status').getByRole('option')).toHaveText(['Done', 'Archive']);
  await check(page, `${ui}-columns-finished`);
  await page.keyboard.press('Escape');

  // It stays where it is over, and what gets ticked from now on is on its own.
  await old.dragTo(lane(page, 'Planned'));
  await expect(old).toBeVisible();
  repo.write('TODO.md', LIST.replace('- [ ] Export', '- [x] Export'));
  await page.getByRole('button', { name: 'Read again' }).click();
  await expect(card(done, 'Export as a spreadsheet')).toBeVisible();
  await expect(old).toContainText('3 things done');
  await old.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Move to “Archive”' }).click();
  await expect(lane(page, 'Archive')).toContainText('Archive 2');
});

const LOOKS = [
  { language: 'de', width: 1360, board: 'Board', archive: 'Archiv' },
  { language: 'zh-CN', width: 860, board: '看板', archive: '归档' },
  { language: 'de', width: 320, board: 'Board', archive: 'Archiv' },
] as const;

for (const look of LOOKS) {
  for (const scheme of ['light', 'dark'] as const) {
    const name = `${look.language}-${scheme}-${look.width}`;
    test(`five columns and the archive fit: ${name}`, async ({ page, world, ui }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await page.setViewportSize({ width: look.width, height: 860 });
      const repo = shop(world);
      await open(page, world, [repo]);
      await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), language: look.language });
      await page.reload();
      await openView(page, look.board);
      const archive = lane(page, look.archive);
      await expect(archive).toContainText(`${look.archive} 1`);
      await check(page, `${ui}-columns-${name}`);
      await archive.locator('summary').click();
      await expect(card(archive, 'Mail service')).toBeVisible();
      await archive.scrollIntoViewIfNeeded();
      await check(page, `${ui}-columns-${name}-open`);
    });
  }
}
