import { appendFileSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { ago, begins, parts, placeOf, user } from './atWork';
import { check, colourOf } from './checks';
import { idOf, lamp, SOON } from './lamps';
import { expect, open, openView, speak, test } from './world';
import { desk, needs, says, teller } from './workshop';

const QUESTION = 'Shall I print them now? I would wait until the paper is there.';

/**
 * It has said its last words, and a command of it still runs. The question goes
 * on with what the agent would do.
 */
test('a question in the last words waits for the user, whatever still runs', async ({ page, world }, info) => {
  const repo = world.repo('shop');
  repo.write('src/sort.ts', 'export const sort = 1;\n');
  repo.commit('feat: sort');
  const cwd = realpathSync(repo.path);
  const talk = teller(world, cwd);
  talk('labels', {
    title: 'Print the labels',
    is: 'idle',
    lines: [user(9, 'Print the labels'), ...begins(8, 'l1', 'npm run dev', 'Show the page while it is made'), says(6, 'l2', `The labels are ready.\n\n>>> !!! [REPLY] ${QUESTION}`)],
  });
  await open(page, world, [repo]);
  await page.evaluate((id) => {
    localStorage.setItem(`owo-board-part:${id}`, 'desks');
    localStorage.setItem('owo-desks-view', 'flat');
  }, await idOf(page, 'shop'));
  await speak(page, 'en');
  await openView(page, 'Board');

  const labels = desk(page, 'Print the labels');
  await expect(labels).toContainText(`Asks you: [REPLY] ${QUESTION}`);
  await expect(labels.locator('.desk-number')).toHaveText('1');
  expect(await colourOf(labels.locator('.desk__top .tag, .desk__top .badge'))).toBe('orange');
  await expect(needs(page).getByRole('listitem')).toHaveCount(1);
  await expect(needs(page)).toContainText(QUESTION);
  await expect(lamp(page, 'shop')).toHaveAttribute('title', /Asks you: .*Shall I print them now\?/, SOON);
  await check(page, `question-${info.project.name}-1360`);

  // The list of conversations says the same.
  await parts(page).getByRole('button', { name: 'Conversations' }).click();
  await expect(page.getByText('Waiting for your answer').first()).toBeVisible();
  await parts(page).getByRole('button', { name: 'Desks' }).click();

  // An answer ends it.
  appendFileSync(join(placeOf(world, cwd), 'labels.jsonl'), `${JSON.stringify({ ...user(0, 'Yes, print them'), timestamp: ago(0) })}\n`);
  await expect(labels.locator('.desk-number')).toHaveCount(0, { timeout: 15_000 });
  await expect(needs(page).getByRole('listitem')).toHaveCount(0);
});
