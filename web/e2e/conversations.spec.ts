import { COUNT, conversations, details, list, LOOKS, parts, rivals, scripts, shop } from './atWork';
import { check, colourOf } from './checks';
import { codexTalk } from './talks';
import { call, expect, open, openView, speak, test } from './world';

test('the board shows who worked in the project, and what each one does', async ({ page, world }) => {
  await conversations(page, world);
  const rows = page.getByRole('region', { name: 'List', exact: true }).getByRole('listitem');
  await expect(rows).toHaveCount(3);
  await expect(rows.filter({ hasText: 'Print the invoices' })).toContainText('Codex');
  await expect(rows.filter({ hasText: 'Sort the customers' })).toContainText('Claude Code');
  await page.getByRole('checkbox', { name: 'Group by agent' }).check();
  const claude = list(page, 'Claude Code').getByRole('listitem');
  // Whoever is at work comes first, and a helper stands with its conversation.
  await expect(claude.first()).toContainText('Sort the customers');
  await expect(claude.first()).toContainText('Working');
  await expect(claude.first()).toContainText('Now: Sort by the last order');
  await expect(claude.first()).toContainText('Opus 5.6 · 1/3 steps done · 1 file changed · 2 subagents · last active');
  await expect(claude.first()).toContainText('In the background: 2 running · 1 done · 1 failed');
  const failure = claude.first().getByText('1 failed', { exact: true });
  await expect(failure.locator('svg')).toHaveCount(1);
  expect(await colourOf(failure)).toBe('red');
  await expect(claude.last()).toContainText('Mail service');
  await expect(claude.last()).not.toContainText('Working');
  // A conversation of Codex is called after its first request.
  await expect(list(page, 'Codex').getByRole('listitem')).toContainText('Print the invoices');

  // Two tests ran side by side, so the time they shared counts once.
  const week = page.locator('.fact > summary').filter({ hasText: 'In the background, last 7 days Tests and checks 6 min' });
  // Side by side they are equally high, whatever they say.
  await expect(page.locator('.fact')).toHaveCount(2);
  const high = () => page.locator('.fact').evaluateAll((cards) => cards.map((card) => Math.round(card.getBoundingClientRect().height)));
  await expect.poll(async () => new Set(await high()).size).toBe(1);
  await week.click();
  await expect(page.getByText('What ran at the same time counts once')).toBeVisible();
  await expect(page.getByRole('list', { name: 'Time for each kind of command' })).toContainText('6 min (10 min one after the other)');

  await page.getByRole('button', { name: 'Show 1 older one' }).click();
  await expect(claude).toHaveCount(3);
  await expect(page.getByRole('button', { name: /older one/ })).toHaveCount(0);

  // The choice stays, for this project.
  await page.reload();
  await openView(page, 'Board');
  await expect(list(page, 'Claude Code')).toBeVisible();
  await parts(page).getByRole('button', { name: 'Cards' }).click();
  await expect(page.getByRole('region', { name: 'Planned', exact: true })).toBeVisible();
});

test('one conversation says what came of it, and leads there', async ({ page, world }) => {
  await conversations(page, world);
  const name = page.getByRole('button', { name: 'Sort the customers', exact: true });
  const window = details(page, 'Sort the customers');
  await name.click();
  await expect(window).toContainText('Let the list of customers be sorted by name and by their last order');
  await expect(window.getByRole('heading', { name: 'Steps 1/3' })).toBeVisible();
  await expect(window.getByRole('img', { name: 'Done' })).toHaveCount(1);
  await expect(window.getByRole('img', { name: 'Open' })).toHaveCount(2);
  await expect(window.getByRole('heading', { name: 'Changed files 1' })).toBeVisible();
  await expect(window).toContainText('Files that were changed with a command cannot be seen here.');
  await expect(window).toContainText('8,000');
  await expect(window).toContainText('≈ $');
  // A file outside the project is not its business.
  await expect(window).not.toContainText('else.md');

  // The helper, and back to where it came from.
  await window.getByRole('button', { name: 'Look for lists' }).click();
  await details(page, 'Look for lists').getByRole('button', { name: 'A subagent of “Sort the customers”' }).click();

  await window.getByRole('button', { name: 'feat: sort customers by name' }).click();
  await expect(page.getByRole('heading', { name: 'feat: sort customers by name' })).toBeVisible();

  await openView(page, 'Board');
  await name.click();
  await window.getByRole('button', { name: 'src/sort.ts' }).click();
  await expect(page.getByText('export const sort = 1;')).toBeVisible();
});

test('a conversation of Codex has an amount only if its speed is known', async ({ page, world, ui }) => {
  const day = new Date(Date.now() - 86_400_000).toISOString().slice(0, 10);
  await conversations(page, world, (repo) => {
    codexTalk(world, repo, 'usual', { request: 'Round the prices', reply: 'Done.', model: 'gpt-5.5', day, used: { output: 1000, speed: 'default' } });
    codexTalk(world, repo, 'unknown', { request: 'Round the taxes', reply: 'Done.', model: 'gpt-5.5', day, used: { output: 2000 } });
  });
  const reason = 'Codex mostly does not note at which speed it answered, so the price is unknown.';
  const open = (name: string) => list(page, 'Codex').getByRole('button', { name, exact: true }).click();
  await open('Round the prices');
  await expect(details(page, 'Round the prices')).toContainText('≈ $');
  await expect(details(page, 'Round the prices')).not.toContainText(reason);
  await page.keyboard.press('Escape');
  await open('Round the taxes');
  const window = details(page, 'Round the taxes');
  await expect(window).toContainText(reason);
  await expect(window).not.toContainText('≈ $');
  await check(page, `${ui}-codex-amount-unknown`);
});

test('in a further folder of the project, the same conversations lead to its history', async ({ page, world }) => {
  await conversations(page, world, (repo) => rivals(world, repo));
  await page.getByRole('list', { name: 'Worktrees of shop' }).getByRole('button', { name: 'print' }).click();
  await expect(page.getByRole('heading', { level: 1 })).not.toHaveText('shop');
  await openView(page, 'Board');
  await page.getByRole('button', { name: 'Sort the customers', exact: true }).click();
  await details(page, 'Sort the customers').getByRole('button', { name: 'feat: sort customers by name' }).click();
  await expect(page.getByRole('heading', { name: 'feat: sort customers by name' })).toBeVisible();
  await expect(page.getByRole('heading', { level: 1 })).not.toHaveText('shop');
});

test('commands in the background say what they are, how long they took and how they ended', async ({ page, world }) => {
  await conversations(page, world);
  await page.getByRole('button', { name: 'Sort the customers', exact: true }).click();
  const window = details(page, 'Sort the customers');
  await expect(window.getByRole('heading', { name: 'Commands in the background 3' })).toBeVisible();
  // Four of the six minutes were the same.
  const kinds = window.getByRole('list', { name: 'Time for each kind of command' });
  await expect(kinds).toContainText('Tests and checks 2 commands · 6 min (10 min one after the other) · includes waiting');
  await expect(kinds).toContainText('Running a service 1 command · 1 running');
  const commands = window.getByRole('list', { name: 'Commands in the background', exact: true }).locator('.chore');
  await expect(commands).toHaveCount(3);
  await expect(commands.first()).toContainText('Show the page while the list is made');
  await expect(commands.first()).toContainText('running');
  // Without words of the agent, its kind is its name.
  const lint = commands.filter({ hasText: '4 min' });
  await expect(lint).toContainText('Tests and checks');
  await expect(lint).toContainText('done');
  const test = commands.filter({ hasText: 'Test the list' });
  await expect(test).toContainText('failed');
  // The command itself is there on demand, without its secret.
  await expect(window.getByText('npm run lint')).toBeHidden();
  await test.getByText('Show the command').click();
  await expect(test.getByText('API_TOKEN=••• flock /tmp/a.lock npm test')).toBeVisible();
  await expect(window).not.toContainText('tomato');
});

test('subagents stand below the one that sent them, and can be read', async ({ page, world }) => {
  await conversations(page, world);
  await page.getByRole('button', { name: 'Sort the customers', exact: true }).click();
  const window = details(page, 'Sort the customers');
  await expect(window.getByRole('heading', { name: 'Started by it 1' })).toBeVisible();
  const first = window.getByRole('listitem').filter({ has: page.getByRole('button', { name: 'Look for lists' }) });
  await expect(first).toContainText('running');
  await first.getByRole('listitem').getByRole('button', { name: 'Count them' }).click();
  const second = details(page, 'Count them');
  await expect(second.getByRole('button', { name: 'A subagent of “Look for lists”' })).toBeVisible();
  await second.getByRole('button', { name: 'Read its conversation' }).click();
  const talk = page.getByRole('list', { name: 'Count them' });
  await expect(talk).toContainText('The conversation that started it');
  await expect(talk).toContainText(COUNT);
  await expect(page.getByRole('button', { name: 'Go on talking…' })).toHaveCount(0);
});

test('a card says what still runs behind it', async ({ page, world }) => {
  await conversations(page, world);
  await parts(page).getByRole('button', { name: 'Cards' }).click();
  const card = page.getByRole('region', { name: 'In progress', exact: true }).getByRole('listitem').filter({ hasText: 'Sort the customers' });
  await expect(card).toContainText('2 running in the background');
});

test('Codex says what ran in the background, and an older version is no secret', async ({ page, world }) => {
  await conversations(page, world, (repo) => {
    scripts(world, repo, 'n', 'Print the labels', '0.180.0', true);
    scripts(world, repo, 'o', 'Fold the letters', '0.155.0', false);
  });
  const missing = 'Codex before 0.162 did not write down which commands ran in the background';
  await page.getByRole('button', { name: 'Print the labels', exact: true }).click();
  const newer = details(page, 'Print the labels');
  await expect(newer.getByRole('heading', { name: 'Commands in the background 1' })).toBeVisible();
  const commands = newer.getByRole('list', { name: 'Commands in the background', exact: true }).locator('.chore');
  await expect(commands).toHaveCount(1);
  await expect(commands).toContainText('Running a service');
  await expect(commands).toContainText('4 min');
  await expect(newer).not.toContainText(missing);
  await page.keyboard.press('Escape');

  await page.getByRole('button', { name: 'Fold the letters', exact: true }).click();
  await expect(details(page, 'Fold the letters')).toContainText(missing);
  await page.keyboard.press('Escape');

  // Nothing ran there at all, so there is nothing to say.
  await page.getByRole('button', { name: 'Print the invoices', exact: true }).click();
  await expect(details(page, 'Print the invoices')).toContainText('Print the invoices');
  await expect(details(page, 'Print the invoices')).not.toContainText('Commands in the background');
});

test('a conversation without usage says so, and does not say zero', async ({ page, world }) => {
  await conversations(page, world);
  await page.getByRole('button', { name: 'Mail service', exact: true }).click();
  const window = details(page, 'Mail service');
  await expect(window).toContainText('Unknown: the record does not say how much it used.');
  await expect(window).not.toContainText('$');
});

test('a card and its conversation lead to each other', async ({ page, world }) => {
  await conversations(page, world);
  await parts(page).getByRole('button', { name: 'Cards' }).click();
  await page.getByRole('region', { name: 'In progress', exact: true }).getByRole('button', { name: 'Sort the customers' }).click();
  const card = page.getByRole('dialog', { name: 'Card' });
  await card.getByRole('button', { name: 'See what it did' }).first().click();
  const window = details(page, 'Sort the customers');
  await expect(window.getByRole('heading', { name: 'Its cards 1' })).toBeVisible();
  await window.getByRole('listitem').filter({ hasText: 'In progress' }).getByRole('button').click();
  await expect(card).toBeVisible();
  await expect(window).toBeHidden();
});

for (const { language, scheme, width } of LOOKS) {
  test(`conversations look right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = shop(world);
    await open(page, world, [repo]);
    const { projects } = await call(page, 'GET', '/projects');
    const base = `/projects/${projects[0].id}/board`;
    const { cards } = await call(page, 'POST', `${base}/scan`, {});
    const { id } = cards.find(({ title }: { title: string }) => title === 'Sort the customers');
    await call(page, 'PUT', `${base}/cards/${id}/labels`, { labels: ['!customers', 'lists'] });
    await page.evaluate((project) => localStorage.setItem(`owo-board-part:${project}`, 'talks'), projects[0].id);
    await speak(page, language);
    await page.setViewportSize({ width, height: 900 });
    await openView(page, language === 'zh-CN' ? '看板' : 'Board');
    await expect(page.locator('.actor')).toHaveCount(3);
    const name = `${ui}-conversations-${language}-${scheme}-${width}`;
    await check(page, `${name}-1`);
    await page.locator('.actor__name').filter({ hasText: 'Sort the customers' }).click();
    await expect(page.locator('.actor-page')).toBeVisible();
    await check(page, `${name}-2`);
    await page.locator('.chores').scrollIntoViewIfNeeded();
    await page.locator('.chore summary').first().click();
    await check(page, `${name}-3`);
    await page.locator('.actor-things').last().scrollIntoViewIfNeeded();
    await check(page, `${name}-4`);
  });
}
