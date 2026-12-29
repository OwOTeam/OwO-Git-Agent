import { mkdirSync, realpathSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { account, limits, line, CALM, OTHER, WEEKLY } from './limits';
import { DAY, write } from './spent';
import { showDesks } from './workshop';
import { call, expect, open, openView, test, type Repo, type World } from './world';
import { openShot, siteVariants, still, type Shot } from './site-scenes';
import { team } from './site-team';

const now = () => Math.floor(Date.now() / 1000);
/** Numbers that look like real ones, and are the same in every picture. */
function dice(seed: number) { let state = seed; return () => ((state = (state * 48_271) % 2_147_483_647) / 2_147_483_647); }
/** Text that no disk can make smaller. */
const noise = (size: number) => { const next = dice(7); return Array.from({ length: size }, () => String.fromCharCode(97 + Math.floor(next() * 26))).join(''); };

/** Conversations of the last weeks, with what every answer has used. */
function talked(world: World, repo: Repo, shot: Shot) {
  const cwd = realpathSync(repo.path), folder = join(world.folder, 'home/agents/claude/projects', cwd.replace(/[^a-zA-Z0-9]/g, '-')), next = dice(11);
  mkdirSync(folder, { recursive: true });
  const talks: [string, string, string, number, number][] = [
    ['购物车和满额包邮', 'Cart and free shipping', 'claude-opus-5-6', 34, 46], ['加快搜索', 'Faster search', 'claude-opus-5-6', 26, 31], ['发票导出成 PDF', 'Export invoices as PDF', 'claude-sonnet-5-6', 19, 24],
    ['深色模式', 'Dark theme', 'claude-sonnet-5-6', 12, 15], ['付款接口换新版', 'New payment API', 'claude-opus-5-6', 6, 20],
  ];
  talks.forEach(([zh, en, model, first, count], number) => {
    const title = shot.words(zh, en), id = `talk-${number}`, at = (index: number) => new Date((now() - first * DAY + index * (Math.min(first, 9) * DAY) / count) * 1000).toISOString();
    const lines: object[] = [{ type: 'custom-title', customTitle: title }, { parentUuid: null, type: 'user', uuid: `u-${id}`, timestamp: at(0), sessionId: id, cwd, message: { content: title } }];
    for (let index = 0; index < count; index += 1) {
      const usage = { input_tokens: Math.round(9000 + next() * 26_000), cache_read_input_tokens: Math.round(260_000 + next() * 900_000), cache_creation_input_tokens: Math.round(12_000 + next() * 40_000), output_tokens: Math.round(2500 + next() * 11_000) };
      lines.push({ parentUuid: null, type: 'assistant', timestamp: at(index + 0.5), sessionId: id, cwd, entrypoint: 'cli', message: { id: `m-${id}-${index}`, model, content: [{ type: 'text', text: shot.words('做好了。', 'Done.') }], stop_reason: 'end_turn', usage } });
    }
    writeFileSync(join(folder, `${id}.jsonl`), lines.map((entry) => `${JSON.stringify(entry)}\n`).join(''));
  });
}

/** What was asked of models from inside the program, over three months. */
function asked(world: World, project: string) {
  const next = dice(23), models: [string, string, string, number][] = [['anthropic', 'claude-sonnet-5-6', 'chat', 3000], ['deepseek', 'deepseek-flash', 'commit_message', 240], ['anthropic', 'claude-opus-5-6', 'conflict', 6200], ['ollama', 'qwen3:8b', 'board', 0]];
  write(world, Array.from({ length: 260 }, () => {
    const back = Math.floor(next() ** 1.5 * 88), [provider, model, feature, price] = models[Math.floor(next() ** 1.4 * models.length)]!, input = Math.round(3000 + next() * 22_000), output = Math.round(300 + next() * 1900);
    return { at: now() - back * DAY - Math.floor(next() * 20_000), project, provider, model, local: provider === 'ollama', feature, tokens: { input, cached: Math.round(input * 1.6), cache_write: 0, output }, cost: Math.round(price * (input + output * 5)), paid: 'key' as const };
  }).sort((a, b) => a.at - b.at));
}

siteVariants((shot) => {
  const shop = (world: World) => { const repo = world.repo(shot.words('纸间书店', 'book-shop')); repo.write('src/cart.ts', 'export const free = 99;\n'); repo.commit('feat: start'); return repo; };

  test('storage', async ({ page, world }) => {
    const repo = shop(world);
    repo.write('.gitignore', 'target/\nnode_modules/\n');
    for (const [path, size] of [['src/catalog.ts', 190_000], ['src/search.ts', 120_000], ['docs/handbook.md', 90_000], ['assets/cover.svg', 240_000]] as const) repo.write(path, noise(size));
    repo.commit('feat: catalog');
    for (const [path, size] of [['target/debug/shop', 1_900_000], ['target/debug/deps/libshop.rlib', 1_100_000], ['target/release/shop', 700_000]] as const) repo.write(path, noise(size));
    for (let at = 0; at < 60; at += 1) repo.write(`node_modules/package-${at}/index.js`, noise(9000 + at * 260));
    repo.git('worktree', 'add', '-q', '-b', 'topic', join(repo.path, '../search-index'));
    await openShot(page, world, shot, [repo]);
    await page.locator('.side').getByRole('button', { name: new RegExp(`^${shot.words('纸间书店', 'book-shop')}`) }).first().click({ button: 'right' });
    await page.getByRole('menuitem', { name: shot.t('storage.title') }).click();
    await expect(page.getByRole('dialog').last()).toContainText('target/debug/shop');
    await still(page, shot, 'storage');
  });

  test('tokens', async ({ page, world }) => {
    const repo = shop(world);
    talked(world, repo, shot);
    await openShot(page, world, shot, [repo]);
    await openView(page, shot.t('tab.board'));
    await page.locator('.board-parts').getByRole('button').nth(1).click();
    await page.locator('.fact > summary').first().click();
    await page.getByText(shot.t('tokens.more')).click();
    await page.getByRole('group', { name: shot.t('tokens.by') }).getByRole('button', { name: shot.t('tokens.by_talks') }).click();
    await expect(page.locator('.tokens__list > li')).toHaveCount(5);
    await still(page, shot, 'tokens');
  });

  test('usage', async ({ page, world }) => {
    await open(page, world, [shop(world)]);
    asked(world, (await call(page, 'GET', '/projects')).projects[0].id as string);
    await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), language: shot.language });
    await page.reload();
    await page.getByRole('button', { name: shot.t('settings.title') }).first().click();
    await page.getByRole('tab', { name: shot.t('settings.usage'), exact: true }).click();
    await expect(page.locator('.usage-total')).toBeVisible();
    await expect(page.locator('.heat__slot:not([data-level="0"])').first()).toBeVisible();
    await still(page, shot, 'usage');
  });

  test('quota', async ({ page, world }) => {
    limits(world, { claude: [CALM, WEEKLY], codex: [OTHER] });
    const { repo, lead } = team(world, shot);
    await openShot(page, world, shot, [repo]);
    await showDesks(page, shot.language, 'flat', lead);
    if (!(await account(page, 'Codex').isVisible())) await line(page).click();
    await expect(account(page, 'Codex')).toBeVisible();
    await still(page, shot, 'quota');
  });

  test('people', async ({ page, world }) => {
    const repo = shop(world), next = dice(5), names = ['Lin Xia', 'Jonas Weber', 'Maya Patel', 'Diego Ruiz'];
    for (let at = 0; at < 110; at += 1) {
      const name = names[Math.floor(next() ** 1.7 * names.length)]!, back = Math.round((110 - at) * 3.1 + next() * 3), size = Math.ceil(next() * 40);
      repo.write(`src/part-${at % 14}.ts`, Array.from({ length: size }, (_, i) => `export const n${i} = ${at};\n`).join(''));
      repo.git('add', '-A');
      repo.git('commit', '-q', '-m', 'feat: work', `--author=${name} <${name.split(' ')[0]!.toLowerCase()}@example.com>`, `--date=@${now() - back * DAY} +0000`);
    }
    await openShot(page, world, shot, [repo]);
    await openView(page, shot.t('tab.history'));
    await page.getByRole('button', { name: new RegExp(`^${shot.t('people.title')}`) }).first().click();
    await expect(page.getByText('Lin Xia').first()).toBeVisible();
    await expect(page.getByText(shot.t('people.loading'))).toHaveCount(0);
    await still(page, shot, 'people');
  });
});
