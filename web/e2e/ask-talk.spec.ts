import type { Page } from '@playwright/test';
import { copyFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Requests } from '../src/api/requests';
import type { TalkAsks } from '../src/api/talkAsks';
import { stopAgents } from './agents';
import { check } from './checks';
import { permitCode, permissions, reader, sharing } from './sharing';
import { talk } from './talks';
import { call, expect, open, speak, test, type Repo, type World } from './world';
import { ago, user } from './atWork';
import { desks, needs, says, teller, workshop } from './workshop';

test.afterEach(stopAgents);

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');
const prompt = (page: Page) => page.getByRole('dialog', { name: /^Allow this question in / });
const activity = (page: Page) => page.getByRole('dialog', { name: 'Agents that use this program' });
const asks = (page: Page, project: string): Promise<TalkAsks> =>
  call(page, 'GET', `/agents/asks?${new URLSearchParams({ project })}`);
const pending = async (page: Page) =>
  ((await call(page, 'GET', '/agents/requests')) as Requests).reads.find((request) => request.ask);
const ask = (agent: Awaited<ReturnType<typeof reader>>, question: string, id = 'lead') =>
  agent.use('ask_talk', { arguments: { agent: 'claude', id, question } });
const compact = (language: 'en' | 'de', count: number) =>
  new Intl.NumberFormat(language, { notation: 'compact', maximumFractionDigits: 1 }).format(count);

function claude(world: World, metered = false) {
  const fixture = join(AGENTS, 'claude');
  if (!metered) {
    world.env.OWO_GIT_AGENT_CLAUDE = fixture;
    return;
  }
  const key = join(world.folder, 'claude-key');
  copyFileSync(fixture, key);
  copyFileSync(join(AGENTS, 'ask_copy.py'), join(world.folder, 'ask_copy.py'));
  world.env.OWO_GIT_AGENT_CLAUDE = key;
}

async function start(page: Page, world: World, repo: Repo) {
  const id = await permitCode(page, repo);
  await call(page, 'GET', '/plans?refresh=true');
  return { id, agent: await reader(page, world, repo) };
}

const pid = (repo: Repo) => {
  const file = join(repo.path, 'ask-pid');
  return existsSync(file) ? readFileSync(file, 'utf8') : '';
};

test('all three levels can be changed and a project can revoke an inherited grant', async ({ page, world, ui }) => {
  claude(world);
  const repo = workshop(world);
  await open(page, world, [repo, world.repo('garden')]);
  const { id, agent } = await start(page, world, repo);
  const panel = await permissions(page);
  const all = panel.getByRole('combobox', { name: 'Default for all projects' });
  const own = panel.getByRole('combobox', { name: 'Conversation sharing · notepad' });
  await expect(all).toHaveValue('first');
  await expect(own).toHaveValue('default');
  for (const level of ['each', 'ask', 'first', 'ask'] as const) {
    await all.selectOption(level);
    await expect.poll(async () => (await sharing(page)).all).toBe(level);
  }
  for (const level of ['ask', 'first', 'each'] as const) {
    await own.selectOption(level);
    await expect.poll(async () => (await sharing(page)).projects[id]).toBe(level);
  }
  await expect(own.locator('option[value="read"]')).toHaveCount(0);
  await check(page, `${ui}-ask-settings`);
  await page.keyboard.press('Escape');

  const held = ask(agent, 'Which notes are finished?');
  await expect(prompt(page)).toBeVisible();
  await expect(prompt(page).getByRole('button', { name: 'Allow for this project' })).toHaveCount(0);
  await expect(prompt(page).getByRole('button', { name: 'Allow once' })).toBeVisible();
  expect(await pending(page)).toMatchObject({ level: 'each', lasting: false });
  await page.keyboard.press('Escape');
  await permissions(page);
  await own.selectOption('first');
  expect((await held).failed).toBe(true);
  await expect.poll(async () => (await sharing(page)).active).toEqual([]);
  await own.selectOption('default');
  await expect.poll(async () => (await sharing(page)).projects).toEqual({});
  await page.keyboard.press('Escape');

  const running = ask(agent, 'wait-copy');
  await expect.poll(() => pid(repo)).toMatch(/^\d+$/);
  await expect.poll(async () => (await asks(page, id)).asks[0]?.state).toBe('running');
  await permissions(page);
  await own.selectOption('each');
  expect((await running).failed).toBe(true);
  await expect.poll(async () => (await asks(page, id)).asks[0]?.state).toBe('stopped');
});

test('only an existing legacy grant shows the reading-only setting', async ({ page, world }) => {
  const legacy = { schema_version: 1, content: { all: true, projects: [] } };
  writeFileSync(join(world.folder, 'home/settings.sharing.json'), JSON.stringify(legacy));
  await open(page, world, [world.repo('garden')]);
  const panel = await permissions(page);
  const all = panel.getByRole('combobox', { name: 'Default for all projects' });
  const own = panel.getByRole('combobox', { name: 'Conversation sharing · garden' });
  await expect(all).toHaveValue('read');
  await expect(all.locator('option[value="read"]')).toBeDisabled();
  await expect(own.locator('option:checked')).toContainText('Allow reading, ask before questions');
  await all.selectOption('first');
  await expect(all.locator('option[value="read"]')).toHaveCount(0);
  await expect(own.locator('option:checked')).toContainText('Ask me the first time');
});

test('a subscription question opens at the desk and history can stop and clear it', async ({ page, world, ui }) => {
  test.slow();
  claude(world);
  const repo = await desks(page, world);
  const { id, agent } = await start(page, world, repo);
  teller(world, world.projects)('parent', { title: 'Planning above', lines: [user(15, 'Plan the next batch'), says(14, 'date', 'Choose a date')] });
  await call(page, 'POST', `/projects/${id}/board/scan`, { above: true, files: null });
  const words = '<b>literal</b>\n**A question in plain text**\n' + 'x'.repeat(2_000) + '\nLast line.';
  const answer = ask(agent, words);
  const request = prompt(page);
  await expect(request.getByRole('button', { name: 'Do not allow', exact: true })).toBeFocused();
  await expect(request.getByRole('button', { name: /^(Only this once|Allow for this project)$/ })).toHaveText([
    'Only this once', 'Allow for this project',
  ]);
  await expect(request).toContainText('agents can read and ask questions');
  await expect(request).toContainText('conversations in the parent folder');
  const saved = await pending(page);
  expect(saved).toMatchObject({ level: 'first', above: true, lasting: true, ask: { payer: 'subscription', talk_tokens: expect.any(Number) } });
  const estimate = saved!.ask!.talk_tokens!;
  expect(estimate).toBeGreaterThan(0);
  const length = `about ${compact('en', estimate)} tokens`;
  await expect(request).toContainText(`Rereading the other conversation, ${length}, will use your Claude Code subscription quota.`);
  const question = request.getByRole('region', { name: 'Question', exact: true });
  expect(await question.textContent()).toBe(words);
  await expect(question.locator('b')).toHaveCount(0);
  await expect(question).toHaveCSS('user-select', 'text');
  expect(await question.evaluate((box) => box.scrollHeight > box.clientHeight && box.scrollWidth <= box.clientWidth + 1)).toBe(true);
  // Round ends would cut off the first and the last line.
  expect(await question.evaluate((box) => parseFloat(getComputedStyle(box).borderRadius))).toBeLessThanOrEqual(12);
  await question.focus();
  await question.press('End');
  await expect.poll(() => question.evaluate((box) => box.scrollTop)).toBeGreaterThan(0);
  await check(page, `${ui}-ask-subscription-long`);

  await page.keyboard.press('Escape');
  const reminder = needs(page).getByRole('listitem').filter({ hasText: 'Codex wants to ask a question' });
  await expect(reminder).toContainText('Claude Code');
  await expect(reminder).toContainText('Notepad 2.0');
  await reminder.getByRole('button').press('Enter');
  await request.getByRole('button', { name: 'Only this once' }).click();
  expect((await answer).failed).toBe(false);
  await expect(request).toHaveCount(0);
  expect((await sharing(page)).projects).toEqual({});
  const finished = (await asks(page, id)).asks[0]!;
  expect(finished).toMatchObject({
    state: 'done',
    asker: { connection: expect.any(String), name: 'Codex', agent: 'codex' },
    agent: 'claude',
    talk: 'lead',
    talk_tokens: estimate,
    question: words,
  });
  const firstPid = pid(repo);

  const waiting = ask(agent, 'wait-copy');
  await request.getByRole('button', { name: 'Allow for this project' }).click();
  await expect(request).toHaveCount(0);
  await expect.poll(async () => (await sharing(page)).projects).toEqual({ [id]: 'ask' });
  await expect.poll(() => pid(repo)).not.toBe(firstPid);
  const panel = await permissions(page);
  await panel.getByRole('button', { name: 'View questions between agents…' }).click();
  const history = activity(page);
  const rows = history.getByRole('list', { name: 'Questions between agents' }).getByRole('listitem');
  await expect(rows).toHaveCount(2);
  await expect(rows.first()).toContainText('In progress');
  await expect(rows.first()).toContainText(`Other conversation, ${length}`);
  expect((await asks(page, id)).asks[0]).toMatchObject({ state: 'running', talk_tokens: estimate });
  // While it runs, only the length is known. The names are not cut off.
  await expect(rows.first()).not.toContainText('unknown');
  for (const route of await rows.locator('.talk-asks__route').all()) {
    expect(await route.evaluate((box) => box.scrollWidth <= box.clientWidth + 1)).toBe(true);
  }
  await expect(rows.last()).toContainText('Codex → Claude Code');
  await expect(rows.last()).toContainText('Notepad 2.0');
  await expect(rows.last()).toContainText('Answered');
  await expect(rows.last()).toContainText(`Other conversation, ${length}`);
  await expect(rows.last()).toContainText(/Used \d[\d,]* tokens/);
  await expect(rows.last().locator('time')).toHaveAttribute('datetime', finished.started_at);
  await expect(history).toContainText('8 questions left this hour');
  await rows.last().locator('summary').click();
  expect(await rows.last().getByRole('region', { name: 'Question' }).textContent()).toBe(words);
  expect(await rows.last().getByRole('region', { name: 'Answer' }).textContent()).toBe(finished.answer);
  await check(page, `${ui}-ask-history`);

  const clear = history.getByRole('button', { name: 'Clear history', exact: true });
  const confirmation = page.getByRole('dialog', { name: /^Clear ended questions in / });
  await clear.click();
  await expect(confirmation.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await page.mouse.click(1, 1);
  await expect(confirmation).toBeVisible();
  await confirmation.getByRole('button', { name: 'Cancel' }).click();
  await expect(rows).toHaveCount(2);
  await clear.click();
  await confirmation.getByRole('button', { name: 'Clear history' }).click();
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText('In progress');
  await expect(history).toContainText('8 questions left this hour');
  await rows.first().getByRole('button', { name: 'Stop', exact: true }).click();
  expect((await waiting).failed).toBe(true);
  await expect(rows.first()).toContainText('Stopped');
  await expect(rows.first().getByRole('button', { name: 'Stop', exact: true })).toHaveCount(0);
  await clear.click();
  await confirmation.getByRole('button', { name: 'Clear history' }).click();
  await expect(history).toContainText('Questions appear here when an agent asks another agent in this project.');
  await expect(history).toContainText('8 questions left this hour');
  await expect.poll(async () => (await asks(page, id)).asks).toEqual([]);
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await expect(page.locator('.visit-notice[data-asks]')).toHaveCount(0);
  await page.locator('.visit-notice').click();
  await activity(page).getByRole('button', { name: 'Questions between agents' }).click();
  await expect(activity(page)).toContainText('8 questions left this hour');
});

test('metered questions still ask individually when sharing is allowed, in German', async ({ page, world, ui }) => {
  claude(world, true);
  const repo = workshop(world);
  await open(page, world, [repo]);
  await speak(page, 'de');
  await page.setViewportSize({ width: 860, height: 860 });
  await page.emulateMedia({ colorScheme: 'dark' });
  const { id, agent } = await start(page, world, repo);
  await call(page, 'POST', '/agents/sharing', { level: 'ask', project: id });
  const reply = ask(agent, 'Welche Notizen sind fertig?');
  const request = page.getByRole('dialog', { name: /^Diese Frage in / });
  await expect(request).toContainText('nach Verbrauch ab');
  await expect(request.getByRole('button', { name: 'Für dieses Projekt erlauben' })).toHaveCount(0);
  await expect(request.getByRole('button', { name: 'Nicht erlauben' })).toBeFocused();
  const saved = await pending(page);
  expect(saved).toMatchObject({ level: 'ask', lasting: false, ask: { payer: 'metered', talk_tokens: expect.any(Number) } });
  await expect(request).toContainText(`Claude Code rechnet das erneute Lesen des anderen Gesprächs (rund ${compact('de', saved!.ask!.talk_tokens!)} Tokens) nach Verbrauch ab`);
  await check(page, `${ui}-ask-metered-de`);
  await request.getByRole('button', { name: 'Einmal erlauben' }).click();
  expect((await reply).failed).toBe(false);
  await expect(request).toHaveCount(0);
  const second = ask(agent, 'Was fehlt noch?');
  await expect(request.getByRole('button', { name: 'Einmal erlauben' })).toBeVisible();
  await request.getByRole('button', { name: 'Nicht erlauben' }).click();
  expect((await second).failed).toBe(true);
});

test('a conversation without recorded usage shows unknown length in Chinese', async ({ page, world, ui }) => {
  test.slow();
  claude(world);
  const repo = workshop(world);
  talk(world, repo, 'no-usage', {
    title: 'Notes without usage', request: 'Make notes', reply: 'Done.',
    model: 'claude-opus-5-6', day: ago(24 * 60).slice(0, 10),
  });
  await open(page, world, [repo]);
  await speak(page, 'zh-CN');
  await page.setViewportSize({ width: 860, height: 860 });
  const { id, agent } = await start(page, world, repo);
  const answer = ask(agent, '记了哪些笔记？', 'no-usage');
  const request = page.getByRole('dialog', { name: /^允许在 .* 里问这一句吗？$/ });
  await expect(request).toContainText('对方对话长度未知，重读会用 Claude Code 的订阅额度。');
  expect(await pending(page)).toMatchObject({ lasting: true, ask: { payer: 'subscription', talk_tokens: null } });
  await check(page, `${ui}-ask-no-length-zh`);
  await request.getByRole('button', { name: '只这一次', exact: true }).click();
  expect((await answer).failed).toBe(false);
  await expect(request).toHaveCount(0);
  expect((await asks(page, id)).asks[0]).toMatchObject({ state: 'done', talk_tokens: null });
  const panel = await permissions(page);
  await panel.getByRole('button', { name: '查看互相问过的话…' }).click();
  const row = page.getByRole('list', { name: '互相问过的话' }).getByRole('listitem');
  await expect(row).toContainText('长度未知');
  await expect(row).toContainText(/实际用了 [\d,]+ token/);
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');

  const missing = ask(agent, '链接做完了吗？', 'missing');
  await expect(request).toContainText('计费方式未知，重读可能按量收费');
  await expect(request.getByRole('button', { name: '允许这个项目' })).toHaveCount(0);
  expect(await pending(page)).toMatchObject({ lasting: false, ask: { payer: 'unknown', talk_tokens: null } });
  await request.getByRole('button', { name: '不允许', exact: true }).click();
  expect((await missing).failed).toBe(true);
});
