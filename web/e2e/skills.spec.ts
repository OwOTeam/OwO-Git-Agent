import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, settled } from './checks';
import { expect, open, test } from './world';

const AGENTS = ['Claude Code', 'Codex'];

for (const [width, scheme] of [
  [1360, 'light'],
  [320, 'dark'],
] as const) {
  test(`skills: switches side by side, projects with their logo: ${width}px`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const user = join(world.folder, 'home/user');
    for (const agent of ['.claude', '.codex']) {
      mkdirSync(join(user, agent, 'skills/notes'), { recursive: true });
      writeFileSync(join(user, agent, 'skills/notes/SKILL.md'), '---\nname: notes\ndescription: Writes notes.\n---\n');
    }
    const shop = world.repo('shop');
    shop.write('logo.svg', '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><circle cx="4" cy="4" r="4" fill="teal"/></svg>');
    shop.commit('feat: a logo');
    const plain = world.repo('plain');
    plain.write('a.txt', 'a\n');
    plain.commit('feat: start');
    await open(page, world, [shop, plain]);
    await page.keyboard.press('Control+,');
    await page.getByRole('tab', { name: 'Skills' }).click();
    await page.setViewportSize({ width, height: 860 });
    await settled(page);

    const boxes = await Promise.all(
      AGENTS.map((agent) => page.getByRole('switch', { name: `notes in ${agent}` }).boundingBox()),
    );
    // On a phone there is only room for one.
    if (width > 1000) {
      expect(Math.abs(boxes[0]!.y - boxes[1]!.y), 'on one line').toBeLessThanOrEqual(1);
      expect(boxes[1]!.x).toBeGreaterThan(boxes[0]!.x + boxes[0]!.width);
    }

    const choice = page.getByRole('combobox', { name: 'Show skills for' });
    await choice.click();
    // The letters in place of a logo are no part of the name.
    await expect(page.getByRole('option', { name: 'plain', exact: true })).toBeVisible();
    await expect(page.getByRole('option', { name: 'shop', exact: true }).locator('img')).toBeVisible();
    await settled(page);
    await check(page, `${ui}-skills-projects-${width}`);

    // Escape and a click beside it close the list, and not the settings.
    const dialog = page.getByRole('dialog');
    await page.keyboard.press('Escape');
    await expect(page.locator('select:open')).toHaveCount(0);
    await expect(dialog).toBeVisible();
    if (width > 1000) {
      await choice.click();
      await page.mouse.click(12, 800);
      await expect(page.locator('select:open')).toHaveCount(0);
      await expect(dialog).toBeVisible();
    }

    await choice.click();
    await page.getByRole('option', { name: 'shop', exact: true }).click();
    await expect(choice.locator('button')).toHaveText('shop');
    await expect(choice.locator('button img')).toBeVisible();
    // Codex cannot do it for one project. That is said once, below the switches.
    const codex = page.getByRole('switch', { name: 'notes in Codex' });
    await expect(codex).toBeDisabled();
    await expect(codex).toHaveAccessibleDescription('Codex can only turn skills off for all projects.');
    await check(page, `${ui}-skills-project-${width}`);
  });
}
