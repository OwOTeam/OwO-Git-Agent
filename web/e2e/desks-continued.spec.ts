import { realpathSync } from 'node:fs';
import { join } from 'node:path';
import { placeOf, user, write } from './atWork';
import { check } from './checks';
import { expect, test } from './world';
import { desk, desks, says } from './workshop';

test('teams with the same name are told apart, and one that goes on in a new record stays', async ({ page, world, ui }) => {
  const repo = await desks(page, world);
  const cwd = realpathSync(repo.path);
  const record = (id: string, [first, ...rest]: object[]) =>
    write(join(placeOf(world, cwd), `${id}.jsonl`), [{ type: 'custom-title', customTitle: '[done-PM] Notepad 2.0' }, { ...first, cwd }, ...rest]);
  const shared = [user(160, 'Then the pictures'), says(150, 't2', 'They are there, too.')];
  record('tablet', [user(170, 'Bring the notepad to the tablet'), says(165, 't1', 'It runs on the tablet.'), ...shared]);

  // Only a second one needs more than the name.
  const teams = page.getByRole('group', { name: 'Which team to show' }).getByRole('button');
  await expect(teams).toHaveCount(2, { timeout: 15_000 });
  await expect(teams.filter({ hasText: /^Notepad 2\.0, since .*\d/ })).toHaveCount(1);
  const other = teams.filter({ hasText: /^Notepad 2\.0, until .*\d/ });
  const before = (await other.textContent())!;
  await other.click();
  await expect(other).toHaveAttribute('aria-pressed', 'true');
  await expect(desk(page, before)).toBeVisible();
  await check(page, `${ui}-desks-same-name`);

  // Its agent goes on in a new record, which begins with a copy of the last messages.
  record('phone', [...shared, user(40, 'Now the phone'), says(10, 't3', 'It runs on the phone.')]);
  await expect(other).not.toHaveText(before, { timeout: 15_000 });
  await expect(teams).toHaveCount(2);
  await expect(other).toHaveAttribute('aria-pressed', 'true');
  await desk(page, (await other.textContent())!).getByRole('button').click();
  const card = page.getByRole('dialog', { name: /^Notepad 2\.0, until/ });
  await expect(card).toContainText('It runs on the phone.');
});
