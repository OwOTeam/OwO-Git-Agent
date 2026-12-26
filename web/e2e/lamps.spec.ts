import { check, colourOf, settled } from './checks';
import { asks, beat, idOf, isOut, lamp, lit, opener, pretend, row, side, SOON, started, strengths, works } from './lamps';
import { call, diverged, expect, open, speak, test } from './world';
import { desk } from './workshop';

test('two lamps below the icon show where somebody works, and lead there', async ({ page, world }) => {
  const [site, shop] = [started(world, 'site'), started(world, 'shop')];
  works(world, shop);
  works(world, shop, 'Rename the notes');
  await open(page, world, [site, shop]);
  await expect(lamp(page, 'shop')).toBeVisible(SOON);
  await expect(lamp(page, 'shop')).toHaveAttribute('title', /^Claude Code: Running “Try everything”, for \d min; 1 other conversation is at work$/);
  await expect(lamp(page, 'site')).toHaveCount(0);

  // In the empty place below the icon. The words stand where they do without a lamp.
  const box = async (name: string, part: string) => (await row(page, name).locator(part).first().boundingBox())!;
  const [icon, dots, name] = [await box('shop', '.logo'), await box('shop', '.lamp-dots'), await box('shop', '.who-name, .row__name')];
  expect(dots.y).toBeGreaterThanOrEqual(icon.y + icon.height);
  expect(dots.x + dots.width / 2).toBeCloseTo(icon.x + icon.width / 2, 0);
  expect(dots.x + dots.width).toBeLessThan(name.x);
  expect(name.x).toBe((await box('site', '.who-name, .row__name')).x);
  const height = async (name: string) => (await row(page, name).boundingBox())!.height;
  expect(await height('shop')).toBe(await height('site'));

  await lamp(page, 'shop').click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('shop');
  await expect(desk(page, 'Repair the sorting')).toBeVisible();
  // Only this time. The board begins where the user chose to.
  const project = await idOf(page, 'shop');
  expect(await page.evaluate((id) => localStorage.getItem(`owo-board-part:${id}`), project)).toBeNull();
  // From another view of the same project, too.
  await page.getByRole('tab', { name: 'History' }).click();
  await expect(desk(page, 'Repair the sorting')).toHaveCount(0);
  await lamp(page, 'shop').click();
  await expect(desk(page, 'Repair the sorting')).toBeVisible();
});

test('a question and a used up quota look different, without any lamp', async ({ page, world }) => {
  const [icons, print] = [started(world, 'icons'), started(world, 'print')];
  works(world, icons);
  asks(world, icons);
  isOut(world, print);
  await open(page, world, [icons, print]);
  // Whoever waits comes first, although somebody else works.
  await expect(lamp(page, 'icons')).toHaveAttribute('title', /Asks you: Which size shall the icons have\?/, SOON);
  await expect(lamp(page, 'print')).toHaveAttribute('title', 'Claude Code: the quota is used up');
  await expect(side(page).locator('.lamp-dots')).toHaveCount(0);
  const fill = (name: string) => lamp(page, name).locator('circle').evaluate((circle) => getComputedStyle(circle).fill);
  expect(await fill('icons')).not.toBe(await fill('print'));
  expect(await beat(page)).toBeNull();
});

test('nothing is said about projects whose conversations may not be read', async ({ page, world }) => {
  const shop = started(world, 'shop');
  works(world, shop);
  await open(page, world, [shop]);
  await expect(lamp(page, 'shop')).toBeVisible(SOON);
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), read_claude: false });
  const read = page.waitForResponse('**/api/v1/agents/lamps');
  await page.reload();
  expect(await (await read).json()).toEqual([]);
  await settled(page);
  await expect(side(page).locator('.lamp')).toHaveCount(0);
});

test('conflicts and an open file do not come before the desks', async ({ page, world, ui }) => {
  const [site, shop] = [started(world, 'site'), diverged(world)];
  works(world, shop);
  try {
    shop.git('merge', '-q', 'main');
  } catch {
    // Both have changed the same line.
  }
  await open(page, world, [site, shop]);
  await row(page, 'shop').getByRole('button').first().click();
  await expect(page.getByRole('tab', { name: /^Conflicts/ })).toHaveAttribute('aria-selected', 'true');
  await side(page).getByRole('treeitem', { name: 'greeting.txt' }).click();
  await expect(page.getByRole('tab', { name: 'File' })).toHaveAttribute('aria-selected', 'true');
  await row(page, 'site').getByRole('button').first().click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('site');
  await lamp(page, 'shop').click(SOON);
  await expect(desk(page, 'Repair the sorting')).toBeVisible();
  // The conflict is known by now, and the desks are still there.
  await expect(page.getByRole('tab', { name: /^Conflicts/ })).toBeVisible();
  await expect(page.getByRole('tab', { name: 'Board' })).toHaveAttribute('aria-selected', 'true');
  await settled(page);
  await check(page, `lamps-${ui}-conflict`);
});

test('all lamps have one beat, which ends with the motion, with the switch and in the background', async ({ page, world }) => {
  await open(page, world, [started(world, 'shop'), started(world, 'site')]);
  const service = await pretend(page);
  const [shop, site] = [await idOf(page, 'shop'), await idOf(page, 'site')];
  await service.say([lit(shop, 'works')]);
  await expect(lamp(page, 'shop')).toBeVisible();
  // One that comes later joins in.
  await service.say([lit(shop, 'works'), lit(site, 'works')]);
  await expect.poll(async () => (await strengths(page)).map((one) => one === 1)).toEqual([true, false, true, false]);
  await expect.poll(async () => (await strengths(page)).map((one) => one === 1)).toEqual([false, true, false, true]);

  // Nobody can see it.
  const see = (state: string) =>
    page.evaluate((state) => {
      Object.defineProperty(document, 'visibilityState', { value: state, configurable: true });
      document.dispatchEvent(new Event('visibilitychange'));
    }, state);
  await see('hidden');
  const [still, asked] = [await beat(page), service.count()];
  await page.waitForTimeout(6_000);
  expect([await beat(page), service.count()]).toEqual([still, asked]);
  await see('visible');
  await expect.poll(() => beat(page)).not.toBe(still);

  // With the switch only the lamps stand still, and a word says what they mean.
  const settings = async () => {
    await page.getByRole('button', { name: 'Settings', exact: true }).first().click();
    return page.getByRole('switch', { name: 'Blinking lamps' });
  };
  await (await settings()).click();
  await page.keyboard.press('Escape');
  await expect.poll(() => strengths(page)).toEqual([1, 1, 1, 1]);
  expect(await beat(page)).toBeNull();
  expect(await page.evaluate(() => document.documentElement.dataset.motion)).toBe('on');
  await expect(row(page, 'shop')).toContainText('working');
  await service.say([lit(shop, 'works')]);
  await page.reload();
  await expect(row(page, 'shop')).toContainText('working');
  await expect(row(page, 'site')).not.toContainText('working');
  await (await settings()).click();
  await page.keyboard.press('Escape');
  await expect.poll(() => beat(page)).not.toBeNull();
  await expect(row(page, 'shop')).not.toContainText('working');

  // The same if the system wants no motion. Then there is nothing to switch.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await expect(row(page, 'shop')).toContainText('working');
  expect(await beat(page)).toBeNull();
  await expect.poll(() => strengths(page)).toEqual([1, 1]);
  await expect(await settings()).toBeDisabled();
});

test('a list that is folded up still shows it, with one lamp that breathes', async ({ page, world, ui }) => {
  const [shop, icons] = [started(world, 'shop'), started(world, 'icons')];
  works(world, shop);
  await open(page, world, [shop, icons]);
  await expect(lamp(page, 'shop')).toBeVisible(SOON);
  await page.getByRole('button', { name: ui === 'glass' ? 'Hide projects' : 'Fold the project list' }).click();
  const holder = ui === 'glass' ? opener(page, ui) : lamp(page, 'shop');
  await expect(holder.locator('.lamp-dots > i')).toHaveCount(1);
  const strength = async () => (await strengths(page))[0]!;
  await expect.poll(strength, { intervals: [200] }).toBeLessThan(0.5);
  await expect.poll(strength, { intervals: [200] }).toBeGreaterThan(0.9);
  // It holds its breath in between. For that time, the browser has nothing to draw.
  const still = await page.evaluate(async () => {
    const isBreathing = () => document.getAnimations().some(({ effect }) => effect instanceof KeyframeEffect && effect.target?.closest('.lamp-dots'));
    const [pictures, end] = [[] as boolean[], performance.now() + 3_000];
    while (performance.now() < end) {
      await new Promise(requestAnimationFrame);
      pictures.push(isBreathing());
    }
    return pictures.filter((breathes) => !breathes).length / pictures.length;
  });
  expect(still).toBeGreaterThan(0.25);
  if (ui === 'glass') {
    await expect(holder).toHaveAttribute('title', 'Show projects\nshop: working');
    await expect(holder).toHaveAccessibleName('Show projects · shop: working');
  } else {
    // Only the picture is left of the row, and the name is in the label of its button.
    const project = side(page).getByRole('button', { name: 'shop', exact: true });
    const [icon, dot] = [(await project.locator('.logo').boundingBox())!, (await holder.locator('i').boundingBox())!];
    expect(dot.y).toBeGreaterThanOrEqual(icon.y + icon.height);
    expect(dot.x + dot.width / 2).toBeCloseTo(icon.x + icon.width / 2, 0);
  }
  await check(page, `lamps-${ui}-folded`);

  // Somebody who waits for the user covers the lamp.
  asks(world, shop);
  await expect(holder.locator('.lamp-mark')).toBeVisible(SOON);
  await expect(holder.locator('.lamp-dots')).toHaveCount(0);
  await check(page, `lamps-${ui}-folded-waits`);
});

test('a group that is folded up says in how many of its projects somebody works', async ({ page, world }) => {
  const names = ['icons', 'print', 'shop'];
  await open(page, world, names.map((name) => started(world, name)));
  for (const project of (await call(page, 'GET', '/projects')).projects) await call(page, 'PUT', `/projects/${project.id}`, { ...project, group: 'Work' });
  await page.reload();
  const service = await pretend(page);
  const [icons, print] = [await idOf(page, 'icons'), await idOf(page, 'print')];
  await service.say([lit(icons, 'works'), lit(print, 'works')]);
  const group = side(page).getByRole('button', { name: /^Work/ });
  await expect(lamp(page, 'icons')).toBeVisible();
  await expect(group.locator('.lamp-group')).toHaveCount(0);
  await group.click();
  await expect(side(page).locator('.lamp')).toHaveCount(0);
  await expect(group).toHaveAccessibleName(/2 projects at work/);
  await expect(group.locator('.lamp-dots > i')).toHaveCount(2);
  await expect(group.locator('.lamp-group')).toHaveAttribute('title', 'icons: working\nprint: working');
  await service.say([lit(icons, 'works'), lit(print, 'waits')]);
  await expect(group).toHaveAccessibleName(/1 project waits for you/);
  await expect(group.locator('.lamp-group')).toHaveAttribute('title', 'print: waits for you\nicons: working');
});

const LANGUAGES = {
  'zh-CN': { fold: '收起项目列表', still: '在做' },
  en: { fold: 'Fold the project list', still: 'working' },
  de: { fold: 'Projektliste einklappen', still: 'in Arbeit' },
};

for (const { language, scheme, width } of [
  { language: 'zh-CN', scheme: 'light', width: 1360 },
  { language: 'de', scheme: 'dark', width: 1360 },
  { language: 'de', scheme: 'light', width: 860 },
  { language: 'en', scheme: 'dark', width: 860 },
  { language: 'de', scheme: 'dark', width: 320 },
  { language: 'zh-CN', scheme: 'light', width: 320 },
] as const) {
  test(`the lamps fit in ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    const words = LANGUAGES[language];
    const name = (part: string) => `lamps-${part}-${ui}-${language}-${scheme}-${width}`;
    await page.emulateMedia({ colorScheme: scheme });
    const repos = ['shop', 'customer-portal-with-a-very-long-name', 'icons', 'print', 'site'].map((one) => started(world, one));
    repos[1]!.git('switch', '-q', '-c', 'feature/a-branch-with-a-name-that-does-not-fit');
    repos[1]!.write('b.txt', 'b\n');
    works(world, repos[0]!);
    works(world, repos[1]!);
    asks(world, repos[2]!);
    isOut(world, repos[3]!);
    await open(page, world, repos);
    await speak(page, language);
    await page.setViewportSize({ width, height: 860 });
    const button = opener(page, ui);
    const isAway = width <= 860;
    if (isAway) {
      await expect(button.locator('.lamp-mark')).toBeVisible(SOON);
      await check(page, name('away'));
      await button.click();
    }
    await expect(side(page).locator('.lamp')).toHaveCount(4, SOON);
    await expect(side(page).locator('.lamp').first()).toBeInViewport();
    await check(page, name('open'));
    expect(await colourOf(side(page).locator('.lamp-dots > i').first())).toBe('blue');

    await page.emulateMedia({ colorScheme: scheme, reducedMotion: 'reduce' });
    await expect(side(page).getByText(words.still, { exact: true })).toHaveCount(2);
    await check(page, name('still'));
    if (ui === 'classic' && !isAway) {
      await page.getByRole('button', { name: words.fold }).click();
      await expect(side(page).locator('.lamp')).toHaveCount(4);
      await check(page, name('rail'));
      return;
    }
    const { projects } = await call(page, 'GET', '/projects');
    for (const project of projects) await call(page, 'PUT', `/projects/${project.id}`, { ...project, group: 'Atelier' });
    await page.reload();
    if (isAway) await button.click();
    await side(page).getByRole('button', { name: /^Atelier/ }).click();
    await expect(side(page).locator('.lamp-group')).toBeVisible(SOON);
    await check(page, name('group'));
  });
}
