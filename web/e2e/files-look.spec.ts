import { writeFileSync } from 'node:fs';
import { check, settled } from './checks';
import { diagram, pdf, png } from './samples';
import { call, expect, open, test, useModel } from './world';

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'en', scheme: 'dark', width: 1920 },
  { language: 'de', scheme: 'light', width: 390 },
  { language: 'zh-CN', scheme: 'light', width: 320 },
] as const;

const README = `---
title: Handbook
---

# Handbook

Start the service with \`serve\`. It listens on port 7421 of this computer.

| Command | What it does |
| --- | --- |
| \`serve\` | Runs without a window |

- [x] works offline
- [ ] prints pages

> Nothing leaves the computer.

\`\`\`bash
owo-git-agent serve --port 7421
\`\`\`
`;

test('Markdown distinguishes commands, tasks and links from surrounding text', async ({ page, world, ui }) => {
  const repo = world.repo('handbook');
  repo.write('README.md', README + '\n- ordinary\n\n[plan](docs/plan.md) [website](https://example.com) ![logo](https://example.com/a.png)**Bold**\n');
  repo.write('docs/plan.md', '# Plan\n');
  repo.commit('docs: handbook');
  await open(page, world, [repo]);
  await page.getByRole('treeitem', { name: 'README.md' }).click();
  const read = page.locator('.file-page .md__page');
  const items = read.locator('li');
  await expect(items.filter({ hasText: 'works offline' })).toHaveCSS('list-style-type', 'none');
  await expect(items.filter({ hasText: 'prints pages' })).toHaveCSS('list-style-type', 'none');
  await expect(items.filter({ hasText: 'ordinary' })).toHaveCSS('list-style-type', 'disc');
  const plan = read.getByText('plan', { exact: true });
  await expect(plan).toHaveAttribute('title', 'docs/plan.md');
  await expect(plan).not.toHaveAttribute('href');
  await expect(plan).toHaveCSS('text-decoration-line', 'underline');
  const website = read.getByRole('link', { name: 'website' });
  await expect(website).toHaveCSS('text-decoration-line', 'underline');
  expect(await website.evaluate((link) => getComputedStyle(link, '::after').content)).toContain('↗');
  const ink = await read.getByText('Bold').evaluate((word) => getComputedStyle(word).color);
  await expect(plan).toHaveCSS('color', ink);
  await expect(website).not.toHaveCSS('color', ink);
  await expect(read.locator('pre .code-title').first()).toHaveCSS('color', ink);
  await expect(read.locator('[data-external]')).not.toHaveCSS('margin-inline-end', '0px');
  await check(page, `${ui}-markdown-signs`);
});

test('editing beside Ask AI keeps save, find and close on the same row', async ({ page, world, model, ui }) => {
  const repo = world.repo('handbook');
  repo.write('README.md', README);
  repo.commit('docs: handbook');
  await page.setViewportSize({ width: 1280, height: 800 });
  await open(page, world, [repo]);
  await useModel(page, model);
  await page.getByRole('treeitem', { name: 'README.md' }).click();
  const tools = page.locator('.file-page__do');
  const close = tools.getByRole('button', { name: 'Close README.md' });
  await expect(close).toHaveText('');
  await expect(close).toHaveClass(/close-button/);
  await tools.getByRole('button', { name: 'Edit', exact: true }).click();
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await expect(page.getByLabel('Your question')).toBeInViewport();
  await expect(tools.getByRole('button', { name: 'Save' })).toBeVisible();
  await expect(close).toBeInViewport({ ratio: 1 });
  await settled(page);
  const centers = await tools.getByRole('button').evaluateAll((buttons) =>
    buttons.map((button) => {
      const { top, height } = button.getBoundingClientRect();
      return top + height / 2;
    }),
  );
  expect(centers).toHaveLength(5);
  expect(Math.max(...centers) - Math.min(...centers)).toBeLessThan(1);
  await check(page, `${ui}-edit-with-assistant`);
  await close.click();
  await expect(tools).toHaveCount(0);
});

for (const look of LOOKS) {
  test(`previews and editing look right: ${look.language}, ${look.scheme}, ${look.width}px`, async ({ page, world, ui }) => {
    // Five screens are examined, one after the other.
    test.slow();
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize({ width: look.width, height: 860 });
    const repo = world.repo('handbook');
    const put = (file: string, content: string | Buffer) => writeFileSync(`${repo.path}/${file}`, content);
    put('a.md', README);
    put('b.drawio', diagram.before);
    put('c.png', png(320, 200, [255, 255, 255]));
    put('d.pdf', pdf(['Cover', 'Price: 100']));
    put('e.ts', 'export const port = 7421;\n');
    repo.commit('docs: handbook');
    put('a.md', README.replace('port 7421 of', 'port 8080 of').replace('- [ ] prints pages\n', '- [ ] prints pages\n- [ ] speaks\n'));
    put('b.drawio', diagram.after);
    put('c.png', png(320, 200, [220, 40, 40]));
    put('d.pdf', pdf(['Cover', 'Price: 120']));
    put('e.ts', 'export const port = 8080;\nexport const host = "127.0.0.1";\n');
    await open(page, world, [repo]);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language: look.language });
    await page.reload();
    await expect(page.locator('html')).toHaveAttribute('lang', look.language);
    const shown = { a: '.md mark', b: '.diagram-changes', c: '.sight img', d: '.sight img', e: '.diff' };
    const narrow = ui === 'glass' && look.width < 1024;
    for (const [name, content] of Object.entries(shown)) {
      if (narrow && name !== 'a') await page.locator('.top .icon-btn:visible').first().click();
      await page.getByRole('button', { name: new RegExp(`\\b${name}\\.\\w+$`) }).first().click();
      // The PDF viewer is large and starts slowly on a busy computer.
      await expect(page.locator(content).last()).toBeVisible({ timeout: 20_000 });
      if (name === 'e') {
        await page.locator('.diff td').last().dblclick();
        await page.keyboard.type('// ');
      }
      await page.waitForLoadState('networkidle');
      await check(page, `${ui}-${look.language}-${look.scheme}-${look.width}-file-${name}`);
    }
  });
}
