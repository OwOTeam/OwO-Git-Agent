// The office needs a browser that paints 3D without a graphics card. Playwright allows that choice only for a whole file.
import { stopAgents } from './agents';
import { drawn, lendGraphics, SOFTWARE } from './graphics';
import { desk, showDesks } from './workshop';
import { expect, open, test } from './world';
import { assertAppearance, siteVariants, still } from './site-scenes';
import { team } from './site-team';

test.afterEach(stopAgents);

test.use({ launchOptions: SOFTWARE });

siteVariants((shot) => {
  for (const view of ['solid', 'flat'] as const) {
    test(view, async ({ page, world }) => {
      await page.emulateMedia({ colorScheme: shot.theme, reducedMotion: 'reduce' });
      if (view === 'solid') await lendGraphics(page);
      const { repo, lead, waiting } = team(world, shot);
      await open(page, world, [repo]);
      await showDesks(page, shot.language, view, lead);
      await assertAppearance(page, shot);
      // desks-solid.spec.ts: canvas plus a painted frame, and the shared desk article in both views.
      const canvas = page.locator('.solid canvas');
      if (view === 'solid') {
        await expect(canvas).toBeVisible({ timeout: 20_000 });
        await expect.poll(async () => (await drawn(page)).pictures).toBeGreaterThan(0);
        await expect(desk(page, lead)).toHaveAttribute('data-placed', '');
        await expect(desk(page, waiting)).toHaveAttribute('data-placed', '');
      } else {
        await expect(canvas).toHaveCount(0);
      }
      await expect(desk(page, waiting)).toBeVisible();
      await still(page, shot, view);
    });
  }
});
