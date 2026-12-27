import type { Page } from '@playwright/test';
import { check } from './checks';
import { lendGraphics, SOFTWARE, still } from './graphics';
import { expect, openView, test } from './world';
import { desk, desks } from './workshop';

// Of the whole file: it takes a browser of its own.
test.use({ launchOptions: SOFTWARE });

interface ShownNick {
  text: string;
  lang: string;
  dir: string;
  translate: string;
}

/** Reads every desk's title and nickname metadata from the visible floor or plates. */
async function readNicks(page: Page): Promise<Record<string, ShownNick>> {
  return page.getByRole('article').evaluateAll((articles) =>
    Object.fromEntries(
      articles.map((article) => {
        const button = article.querySelector('h3 button')!;
        const bdi = article.querySelector<HTMLElement>('.desk-nick')!;
        return [
          button.textContent!.trim(),
          {
            text: bdi.textContent!.trim(),
            lang: bdi.getAttribute('lang') ?? '',
            dir: bdi.getAttribute('dir') ?? '',
            translate: bdi.getAttribute('translate') ?? '',
          },
        ];
      }),
    ),
  );
}

function checkNickShape(nick: ShownNick) {
  expect(nick.text.length).toBeGreaterThan(0);
  expect([...nick.text].length).toBeLessThanOrEqual(18);
  expect(nick.lang).toMatch(/^[a-z]{2,3}(-[A-Z][a-z]{3})?$/);
  expect(nick.dir).toBe(nick.lang === 'ar' || nick.lang === 'he' ? 'rtl' : 'ltr');
  expect(nick.translate).toBe('no');
}

test('flat desks show unique, persistent nicknames that match the small card and read after the title', async ({ page, world }) => {
  await desks(page, world, 'en', 'flat');
  await expect(page.getByRole('article')).toHaveCount(7);
  const first = await readNicks(page);
  const values = Object.values(first);
  expect(values).toHaveLength(7);
  expect(new Set(values.map(({ text }) => text.toLowerCase())).size).toBe(7);
  values.forEach(checkNickShape);

  // Button accessible name stays the conversation title, and description puts the nickname before state/doing.
  const lead = desk(page, 'Notepad 2.0');
  const leadButton = lead.getByRole('button');
  const leadNick = first['Notepad 2.0']!;
  await expect(leadButton).toHaveAccessibleName('Notepad 2.0');
  const leadOrder = await leadButton.evaluate((button) => {
    const ids = (button.getAttribute('aria-describedby') ?? '').split(/\s+/).filter(Boolean);
    return ids.map((id) => document.getElementById(id)?.textContent?.trim() ?? '');
  });
  expect(leadOrder[0]).toBe(leadNick.text);

  // Subagent desks have their own unique nickname too.
  expect(first['Find what still has the old name']).toBeDefined();
  expect(first['Find what still has the old name']!.text).not.toBe(leadNick.text);

  // Reloading keeps every desk's nickname unchanged.
  await page.reload();
  await openView(page, 'Board');
  await expect(page.getByRole('article')).toHaveCount(7);
  expect(await readNicks(page)).toEqual(first);

  // Clicking a desk or subagent opens a small card with the exact same nickname.
  for (const title of ['Print a note', 'Find what still has the old name']) {
    const expected = first[title]!;
    await desk(page, title).getByRole('button').click();
    const card = page.getByRole('dialog', { name: title });
    const cardNick = card.locator('.desk-nick');
    await expect(cardNick).toBeVisible();
    await expect(cardNick).toHaveText(expected.text);
    await expect(cardNick).toHaveAttribute('lang', expected.lang);
    await expect(cardNick).toHaveAttribute('dir', expected.dir);
    await expect(cardNick).toHaveAttribute('translate', 'no');
    await page.keyboard.press('Escape');
    await expect(card).toHaveCount(0);
  }
});

for (const width of [1360, 860] as const) {
  test(`flat desk nicknames fit in de at ${width}`, async ({ page, world, ui }) => {
    await page.setViewportSize({ width, height: 860 });
    await desks(page, world, 'de', 'flat');
    await expect(page.getByRole('article')).toHaveCount(7);
    const nicks = await readNicks(page);
    Object.values(nicks).forEach(checkNickShape);
    await check(page, `desk-names-flat-${ui}-de-${width}`);
    await desk(page, 'Print a note').getByRole('button').click();
    const card = page.getByRole('dialog', { name: 'Print a note' });
    await expect(card.locator('.desk-nick')).toHaveText(nicks['Print a note']!.text);
    await check(page, `desk-names-card-${ui}-de-${width}`);
  });
}

test.describe('solid', () => {
  test.beforeEach(({ page }) => lendGraphics(page));

  test('solid plates carry the exact same nicknames as flat desks and cards', async ({ page, world, ui }) => {
    // Nobody can ask a picture what is written in it, so whatever is painted is noted.
    await page.addInitScript(() => {
      const painted: string[] = ((window as unknown as { painted: string[] }).painted = []);
      const paint = CanvasRenderingContext2D.prototype.fillText;
      CanvasRenderingContext2D.prototype.fillText = function (...words) {
        painted.push(words[0]);
        paint.apply(this, words);
      };
    });
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.setViewportSize({ width: 1360, height: 860 });
    await desks(page, world, 'en', 'flat');
    const flat = await readNicks(page);

    await page.getByRole('button', { name: '3D', exact: true }).click();
    await expect(page.locator('.solid canvas')).toBeVisible();
    await still(page);
    const solid = await readNicks(page);
    expect(solid).toMatchObject(flat);

    // They stand on the desks in the picture, and the small windows above do not repeat them.
    const painted = await page.evaluate(() => (window as unknown as { painted: string[] }).painted);
    expect(painted).toEqual(expect.arrayContaining(Object.values(flat).map(({ text }) => text)));
    const wide = await page.locator('.plate .desk-nick').evaluateAll((names) => names.map((name) => name.parentElement!.getBoundingClientRect().width));
    expect(Math.max(...wide)).toBeLessThanOrEqual(1);

    await desk(page, 'Print a note').getByRole('button').click();
    const card = page.getByRole('dialog', { name: 'Print a note' });
    await expect(card.locator('.desk-nick')).toHaveText(flat['Print a note']!.text);
    await page.keyboard.press('Escape');

    await check(page, `desk-names-solid-${ui}-en-1360`);
  });

  for (const width of [1360, 860] as const) {
    test(`solid desk nicknames fit in de at ${width}`, async ({ page, world, ui }) => {
      await page.emulateMedia({ reducedMotion: 'reduce' });
      await page.setViewportSize({ width, height: 860 });
      await desks(page, world, 'de', 'solid');
      if (await page.locator('.desks').evaluate((one) => one.clientWidth >= 800)) {
        await expect(page.locator('.solid canvas')).toBeVisible();
        await still(page);
      }
      const nicks = await readNicks(page);
      Object.values(nicks).forEach(checkNickShape);
      await check(page, `desk-names-solid-${ui}-de-${width}`);
    });
  }
});
