import { LOOKS } from './atWork';
import { check, colourOf, movedMeanwhile } from './checks';
import { mistakes } from './client';
import { call, expect, open, openView, test } from './world';
import { back, desk, desks, dismissQuota, needs, NEWS, QUESTION, times, workshop } from './workshop';

test('everybody has a desk around the one that leads, and says what goes on', async ({ page, world }) => {
  await desks(page, world);
  const lead = desk(page, 'Notepad 2.0');
  await expect(lead).toContainText('PM · Claude Code');
  await expect(lead).toContainText('Working');
  await expect(page.getByRole('article')).toHaveCount(7);

  const sort = desk(page, 'Sort the notes');
  await expect(sort).toContainText('Sort by colour');
  await expect(sort).toContainText('2 of 4 steps done');
  expect(await colourOf(sort.locator('.desk-steps progress'))).toBe('blue');
  // One that failed does not hide the one that went well.
  await expect(sort).toContainText('1 done, 1 failed, 1 running');
  await expect(sort.locator('.desk-mark')).toHaveCount(3);

  const helper = desk(page, 'Find what still has the old name');
  await expect(helper).toContainText('Helper of Claude Code');
  await expect(helper).toContainText('Working');
  await expect(desk(page, 'Repair a typing error')).toContainText('perhaps waiting for your permission');

  // A failure goes to the one that leads first, so it is red and has no number.
  const print = desk(page, 'Print a note');
  await expect(print).toContainText('“Test the printing” failed');
  expect(await colourOf(print.locator('.desk__top .tag, .desk__top .badge'))).toBe('red');
  await expect(print.locator('.desk-number')).toHaveCount(0);

  // Only the question is for the user, with the same number at both places.
  expect(await colourOf(desk(page, 'Icons for the places').locator('.desk__top .tag, .desk__top .badge'))).toBe('orange');
  await expect(needs(page).getByRole('listitem')).toHaveCount(1);
  await expect(needs(page)).toContainText(QUESTION);
  await expect(needs(page)).toContainText('Team led by Notepad 2.0');
  await expect(desk(page, 'Icons for the places').locator('.desk-number')).toHaveText('1');

  // Those that ended have given their places away.
  await page.getByText('3 more conversations', { exact: true }).click();
  const rest = page.getByRole('listitem').filter({ has: page.getByRole('button', { name: 'Guide for the first start' }) });
  await expect(rest).toContainText('Shall the pictures be dark or light?');
  await expect(rest).toContainText('Waiting for your answer · Unconfirmed');
  expect(await colourOf(rest.locator('.tag, .badge'))).toBe('grey');
  await page.getByRole('button', { name: 'Share a note' }).click();
  const card = page.getByRole('dialog', { name: 'Share a note' });
  await expect(card).toContainText('Done');
  await expect(card).toContainText(NEWS);
  await expect(card).toContainText('feature/share');
});

test('the small card says all about a desk, and the keyboard gets in and out', async ({ page, world }) => {
  await desks(page, world);
  const button = desk(page, 'Print a note').getByRole('button');
  await button.focus();
  await page.keyboard.press('Enter');
  const card = page.getByRole('dialog', { name: 'Print a note' });
  await expect(card).toBeFocused();
  await expect(card).toContainText('Print a note on A4 and A5');
  await expect(card).toContainText('Test the printing');
  await expect(card).toContainText('18 min');
  await expect(card.getByRole('blockquote')).toHaveText('The tests run.');
  await card.getByText('Exchanged with its lead: 2').click();
  await expect(card).toContainText('Handed out: Print a note');
  await page.keyboard.press('Escape');
  await expect(card).toHaveCount(0);
  await expect(button).toBeFocused();

  // From the question at the top to the desk that asks.
  await dismissQuota(page);
  await needs(page).getByRole('button').click();
  await expect(page.getByRole('dialog', { name: 'Icons for the places' })).toContainText(QUESTION);
  await page.getByRole('button', { name: 'Go on talking…' }).click();
  const chooser = page.getByRole('dialog', { name: 'Where do you want to open it?' });
  await expect(chooser).toContainText('claude --resume icons');
  await chooser.getByRole('button', { name: 'Cancel' }).click();
  // Another desk takes its place, and a click beside closes it.
  await desk(page, 'Notepad 2.0').getByRole('button').click();
  const lead = page.getByRole('dialog', { name: 'Notepad 2.0' });
  await lead.getByText('Exchanged with the others').click();
  await expect(lead).toContainText('Merged. Please try it, too:');
  // The list of the letter is text. It once got the columns of the letters around it, one character wide.
  const items = lead.locator('.desk-said li');
  await expect(items).toHaveCount(2);
  for (const item of await items.all()) expect(await item.evaluate((one) => getComputedStyle(one).display)).toBe('list-item');
  await expect(lead).toContainText('Merged · Share a note');
  await page.getByText('Open a desk for details').click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('looking back shows how it was, and it plays by itself', async ({ page, world }) => {
  await desks(page, world);
  const slider = page.getByRole('slider', { name: 'Which moment to show' });
  const go = (minutes: number) => slider.evaluate((element: HTMLInputElement, at) => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(element, `${at}`);
    element.dispatchEvent(new Event('input', { bubbles: true }));
  }, back(minutes));
  await go(100);
  await expect(needs(page)).toContainText('This is how it was at');
  await expect(desk(page, 'Icons for the places')).toContainText('Working');
  await expect(desk(page, 'Repair a typing error')).toContainText('Had not begun yet');
  await expect(page.locator('.desk-number')).toHaveCount(0);
  const before = await page.locator('.desks__floor').innerText();
  await go(20);
  await expect(desk(page, 'Icons for the places')).toContainText('Waiting for your answer');
  await expect(desk(page, 'Print a note')).not.toContainText('Failed');
  // The same moment looks the same, from wherever one comes.
  await go(100);
  await expect(desk(page, 'Icons for the places')).toContainText('Working');
  expect(await page.locator('.desks__floor').innerText()).toBe(before);

  // The keys move it, and a screen reader hears the time.
  await slider.focus();
  const value = Number(await slider.inputValue());
  await page.keyboard.press('ArrowRight');
  expect(Number(await slider.inputValue())).toBe(value + 60);
  // Soon after midnight, it was yesterday.
  await expect(slider).toHaveAttribute('aria-valuetext', /^(yesterday )?\d\d:\d\d/);

  await times(page).getByRole('button', { name: 'Go on playing' }).click();
  await expect.poll(async () => Number(await slider.inputValue())).toBeGreaterThan(value + 300);
  await times(page).getByRole('button', { name: 'Pause' }).click();
  await times(page).getByRole('button', { name: 'Back to now' }).click();
  await expect(needs(page)).toContainText(QUESTION);
});

test('the answers are as the contract says, and words are only in the second one', async ({ page, world }) => {
  await desks(page, world);
  const { projects } = await call(page, 'GET', '/projects');
  const since = new Date(back(300) * 1000).toISOString();
  const all = await call(page, 'GET', `/projects/${projects[0].id}/board/desks?since=${since}`);
  expect(mistakes('DesksView', all)).toEqual([]);
  expect(JSON.stringify(all)).not.toContain('ends after a week');
  const one = await call(page, 'GET', `/projects/${projects[0].id}/board/desks/claude/share?since=${since}`);
  expect(mistakes('DeskPage', one)).toEqual([]);
  expect(Object.values(one.letters)).toContain(NEWS);
});

test('nothing flickers as long as nothing happens', async ({ page, world }) => {
  await desks(page, world);
  await expect(desk(page, 'Sort the notes')).toBeVisible();
  expect(await movedMeanwhile(page, page.locator('.desks__floor'), '/board/desks')).toBe(0);
});

test('desks that cannot be read any more do not pass for the present', async ({ page, world }) => {
  await desks(page, world);
  await expect(page.getByRole('article')).toHaveCount(7);
  await page.route('**/board/desks?*', (route) => route.fulfill({ status: 500, json: { code: 1000, name: 'internal', detail: '' } }));
  const again = page.locator('.desks').getByRole('button', { name: 'Try again' });
  await expect(again).toBeVisible({ timeout: 12_000 });
  await expect(page.getByRole('article')).toHaveCount(7);
  await page.unroute('**/board/desks?*');
  await again.click();
  await expect(again).toHaveCount(0);
});

test('without a permission nothing is shown, and the page says where to give it', async ({ page, world }) => {
  const repo = workshop(world);
  await open(page, world, [repo]);
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), read_claude: false, read_codex: false });
  await page.reload();
  await openView(page, 'Board');
  await page.getByRole('button', { name: 'Desks', exact: true }).click();
  await expect(page.getByText('Nobody can be seen here yet')).toBeVisible();
  await expect(page.getByRole('article')).toHaveCount(0);
});

for (const { language, scheme, width } of LOOKS) {
  test(`the desks fit in ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await desks(page, world, language);
    await page.setViewportSize({ width, height: 860 });
    await expect(page.getByRole('article')).toHaveCount(7);
    const name = (part: string) => `desks-${part}-${ui}-${language}-${scheme}-${width}`;
    await check(page, name('page'));
    if (language === 'zh-CN') await expect(page.locator('.desk-needs')).toContainText(/等了 2\d 分钟/);
    if (width < 640) {
      // Whoever belongs to nobody stands at the edge, like the one that leads.
      const left = async (title: string) => (await desk(page, title).boundingBox())!.x;
      expect(await left('Repair a typing error')).toBe(await left('Notepad 2.0'));
      expect(await left('Print a note')).toBeGreaterThan(await left('Notepad 2.0'));
    }
    await page.locator('.desk-times').scrollIntoViewIfNeeded();
    await check(page, name('times'));
    await page.getByRole('article').filter({ hasText: 'Print a note' }).getByRole('button').click();
    await expect(page.getByRole('dialog')).toContainText('Print a note on A4 and A5');
    await check(page, name('card'));
  });
}
