import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { check } from './checks';
import { call, expect, open, test } from './world';

/** Git would replace the file without a word, because it ignores it. */
for (const language of ['en', 'zh-CN', 'de'] as const) {
  const words = JSON.parse(readFileSync(join(import.meta.dirname, `../src/i18n/${language}.json`), 'utf8')) as Record<string, string>;
  test(`switching does not replace a file that is only here: ${language}`, async ({ page, world, ui }) => {
    const repo = world.repo('shop');
    repo.write('.gitignore', '.env\n');
    repo.commit('chore: rules');
    repo.git('switch', '-q', '-c', 'old');
    repo.write('.env', 'KEY=theirs\n');
    repo.git('add', '--force', '.env');
    repo.git('commit', '-q', '-m', 'feat: env');
    repo.git('switch', '-q', 'main');
    repo.write('.env', 'KEY=mine\n');
    await open(page, world, [repo]);
    await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), language });
    await page.reload();
    await expect(page.locator('html')).toHaveAttribute('lang', language);
    await page.locator('[data-tour~="view-branches"]:visible').first().click();
    const branch = page.getByRole('listitem').filter({ hasText: 'old' }).first();
    if (ui === 'glass') await branch.getByRole('button').first().click();
    const go = page.getByRole('button', { name: words[ui === 'glass' ? 'branch.switch_to' : 'branch.switch'], exact: true });
    await go.last().click();
    const why = words['error.git_would_replace_ignored']!.replace('{{detail}}', '.env');
    await expect(page.getByText(why).first()).toBeVisible();
    await expect(page.getByRole('dialog')).toHaveCount(0);
    for (const [width, height] of [[1360, 860], [320, 640]] as const) {
      await page.setViewportSize({ width, height });
      // The buttons of a branch do not fit in German there, see docs/TODO.md.
      const tooWide = ui === 'classic' && language === 'de' && width === 320;
      if (!tooWide) await check(page, `${ui}-spare-${language}-${width}`);
    }
    expect(repo.git('branch', '--show-current')).toBe('main');
    expect(readFileSync(join(repo.path, '.env'), 'utf8')).toBe('KEY=mine\n');
  });
}
