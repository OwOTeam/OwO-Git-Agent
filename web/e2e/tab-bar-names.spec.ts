import { diverged, expect, open, speak, test } from './world';

test.skip(({ ui }) => ui !== 'glass', 'only the glass interface moves views to a bottom tab bar');

const WIDTHS = [320, 390] as const;

for (const width of WIDTHS) {
  test(`the bottom tab bar keeps names and a three-digit count apart at ${width}px`, async ({ page, world }) => {
    await page.setViewportSize({ width, height: 844 });
    const repo = diverged(world);
    try {
      repo.git('merge', 'main');
    } catch {
      // The conflict is the point: it adds a fourth tab beside the others.
    }
    for (let at = 0; at < 120; at++) repo.write(`extra/file-${at}.txt`, 'x\n');
    await open(page, world, [repo]);
    await speak(page, 'de');
    const bar = page.getByRole('tablist', { name: 'Ansichten' });
    await expect(bar).toBeVisible();
    const changes = page.getByRole('tab', { name: /Änderungen/ });
    const history = page.getByRole('tab', { name: 'Verlauf' });
    await expect(changes).toBeVisible();
    await expect(history).toBeVisible();
    // The count is written out in full beside the (possibly shortened) name.
    await expect(changes).toContainText(/1\d\d/);
    const [changesBox, historyBox] = await Promise.all([changes.boundingBox(), history.boundingBox()]);
    expect(changesBox && historyBox && changesBox.x + changesBox.width).toBeLessThanOrEqual(historyBox!.x + 1);
  });
}
