import { writeFileSync } from 'node:fs';
import { check } from './checks';
import { diagram, pdf, png } from './samples';
import { call, expect, open, test } from './world';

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
