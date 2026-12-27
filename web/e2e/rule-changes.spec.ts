import type { Page } from '@playwright/test';
import { check } from './checks';
import { test } from './outside';
import { shop } from './shop';
import { call, expect, open, openView } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();
const table = (page: Page) => dialog(page).getByRole('table');
/** A line of the comparison, as one text. */
const line = (page: Page, what: string) => table(page).getByRole('row').filter({ has: page.getByRole('rowheader', { name: what, exact: true }) });

async function openRules(page: Page, section = 'Protection') {
  await openView(page, 'GitHub');
  await page.getByRole('button', { name: section, exact: true }).click();
}

/** With rules and options that this program has never heard of. */
const odd = () => ({
  name: 'Keep main safe',
  bypass_actors: [{ actor_id: 12, actor_type: 'Integration', bypass_mode: 'always' }],
  rules: [
    { type: 'future_rule', parameters: { minutes: 5 } },
    { type: 'pull_request', parameters: { required_approving_review_count: 1, required_review_thread_resolution: false, allowed_merge_methods: ['squash'], future_option: 'x' } },
  ],
});

test('protects a branch after showing both states, and sends it once', async ({ page, world, outside, ui }) => {
  const { hub } = outside;
  await open(page, world, [shop(world).repo]);
  await openRules(page);
  await page.getByRole('button', { name: 'Protect this branch' }).click();
  await expect(dialog(page).getByRole('checkbox', { name: /^No force pushes/ })).toBeChecked();
  await expect(dialog(page).getByRole('checkbox', { name: 'The branch cannot be deleted' })).toBeChecked();
  await expect(dialog(page).getByLabel('Name')).toHaveValue('Protect main');
  await check(page, `${ui}-rule-form`);
  await dialog(page).getByRole('button', { name: 'Next' }).click();
  await expect(line(page, 'Force push')).toHaveText('Force pushAllowedNot allowed');
  await expect(line(page, 'Delete')).toHaveText('DeleteAllowedNot allowed');
  await expect(line(page, 'Push directly')).toHaveText('Push directlyAllowedAllowed');
  await expect(line(page, 'Force push').getByRole('img', { name: 'changed' })).toBeVisible();
  await expect(line(page, 'Push directly').getByRole('img')).toHaveCount(0);
  await expect(dialog(page)).toContainText('including you');
  await check(page, `${ui}-rule-compare`);
  // Leaving sends nothing, and going back keeps what was filled in.
  await dialog(page).getByRole('button', { name: 'Back' }).click();
  await dialog(page).getByRole('checkbox', { name: /^No merge commits/ }).check();
  await dialog(page).getByRole('button', { name: 'Next' }).click();
  await expect(line(page, 'Merge commits')).toHaveText('Merge commitsAllowedNot allowed');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(hub.rules.own.sent).toEqual([]);

  await page.getByRole('button', { name: 'Protect this branch' }).click();
  await dialog(page).getByRole('button', { name: 'Next' }).click();
  await dialog(page).getByRole('button', { name: 'Start protecting' }).click();
  await expect(page.getByText('“Protect main” counts now')).toBeVisible();
  expect(hub.rules.own.sent).toHaveLength(1);
  expect(hub.rules.own.sent[0]!.body).toMatchObject({ name: 'Protect main', enforcement: 'active', bypass_actors: [], rules: [{ type: 'deletion' }, { type: 'non_fast_forward' }] });
  await expect(page.getByRole('heading', { name: 'Protect main' })).toBeVisible();
  await expect(page.getByText('No force push: commits that are there cannot be replaced')).toBeVisible();
});

test('opens from the menu of a branch', async ({ page, world, outside }) => {
  outside.hub.rules.protected = ['main'];
  await open(page, world, [shop(world).repo]);
  await openView(page, 'Branches and backups');
  // The entry is there once GitHub has answered, and so is this mark.
  await expect(page.getByTitle('main is protected on GitHub').first()).toBeVisible();
  await page.getByText('origin/topic', { exact: true }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Protection on GitHub' }).click();
  await page.getByRole('button', { name: 'Protect this branch' }).click();
  await expect(dialog(page).getByLabel('Name')).toHaveValue('Protect topic');
});

test('says what would shut somebody out', async ({ page, world, outside, ui }) => {
  const { hub } = outside;
  hub.rules.own.people = ['ann'];
  await open(page, world, [shop(world).repo]);
  await openRules(page);
  await page.getByRole('button', { name: 'Protect this branch' }).click();
  await dialog(page).getByRole('checkbox', { name: /^Changes only through pull requests/ }).check();
  await dialog(page).getByLabel('How many people have to approve').selectOption('1');
  await dialog(page).getByRole('checkbox', { name: /^Commits have to be signed/ }).check();
  await dialog(page).getByRole('checkbox', { name: 'build' }).check();
  await dialog(page).getByLabel('Another check').fill('biuld');
  await dialog(page).getByRole('button', { name: 'Add', exact: true }).click();
  await check(page, `${ui}-rule-form-more`);
  await dialog(page).getByRole('button', { name: 'Next' }).click();
  await expect(line(page, 'Push directly')).toContainText('Not allowed, only through a pull request');
  await expect(line(page, 'Checks that have to pass')).toContainText('biuld, build');
  await expect(dialog(page)).toContainText('nobody can approve their own pull request');
  await expect(dialog(page)).toContainText('are not signed now');
  await expect(dialog(page)).toContainText('Has not run lately: biuld');
  await check(page, `${ui}-rule-warnings`);
});

test('changes only what was changed, and never writes over somebody else', async ({ page, world, outside, ui }) => {
  const { own } = outside.hub.rules;
  const id = own.add(odd());
  await open(page, world, [shop(world).repo]);
  await openRules(page);
  await page.getByRole('button', { name: 'Change', exact: true }).click();
  await expect(dialog(page)).toContainText('future_rule');
  await expect(dialog(page)).toContainText('1 more person, team or app is an exception');
  await dialog(page).getByLabel('How many people have to approve').selectOption('2');
  await dialog(page).getByRole('button', { name: 'Next' }).click();
  await expect(line(page, 'Approvals')).toHaveText('Approvals1 person2 people');
  await check(page, `${ui}-rule-change`);

  // Somebody else is faster.
  own.sets.find((set) => set.id === id)!.rules.push({ type: 'deletion' });
  await dialog(page).getByRole('button', { name: 'Save on GitHub' }).click();
  await expect(page.getByText('The rules on GitHub have just changed. Nothing was saved.')).toBeVisible();
  expect(own.sent).toEqual([]);
  await dialog(page).getByRole('button', { name: 'Back' }).click();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Change', exact: true }).click();
  await expect(dialog(page).getByRole('checkbox', { name: 'The branch cannot be deleted' })).toBeChecked();
  await dialog(page).getByLabel('How many people have to approve').selectOption('2');
  await dialog(page).getByRole('button', { name: 'Next' }).click();
  await dialog(page).getByRole('button', { name: 'Save on GitHub' }).click();
  await expect(page.getByText('“Keep main safe” is saved')).toBeVisible();
  const [future, pull] = odd().rules;
  const rules = [future, { ...pull!, parameters: { ...pull!.parameters, required_approving_review_count: 2 } }, { type: 'deletion' }];
  expect(own.sent).toEqual([{ method: 'PUT', body: { rules } }]);
});

test('turns off, deletes, and makes it again', async ({ page, world, outside, ui }) => {
  const { own } = outside.hub.rules;
  own.add({ name: 'Keep main safe', rules: [{ type: 'non_fast_forward' }] });
  await open(page, world, [shop(world).repo]);
  await openRules(page);
  // Taking away the last rule would end the protection without asking.
  await page.getByRole('button', { name: 'Change', exact: true }).click();
  await dialog(page).getByRole('checkbox', { name: /^No force pushes/ }).uncheck();
  await expect(dialog(page)).toContainText('To end the protection, turn the ruleset off or delete it.');
  await expect(dialog(page).getByRole('button', { name: 'Next' })).toBeDisabled();
  await dialog(page).getByRole('button', { name: 'Cancel' }).click();
  await page.getByRole('button', { name: 'Turn off', exact: true }).click();
  await expect(line(page, 'Force push')).toHaveText('Force pushNot allowedAllowed');
  await dialog(page).getByRole('button', { name: 'Turn off', exact: true }).click();
  await expect(page.getByText('“Keep main safe” is off. Its content is kept')).toBeVisible();
  expect(own.sent).toEqual([{ method: 'PUT', body: { enforcement: 'disabled' } }]);
  await page.getByRole('button', { name: 'Turn on “Keep main safe”' }).click();
  await dialog(page).getByRole('button', { name: 'Turn on', exact: true }).click();
  await expect(page.getByText('“Keep main safe” is on')).toBeVisible();

  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(dialog(page)).toContainText('To switch it off for a while');
  await expect(dialog(page).getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, `${ui}-rule-delete`);
  await page.keyboard.press('Enter');
  expect(own.sets).toHaveLength(1);
  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await dialog(page).getByRole('button', { name: 'Delete the ruleset' }).click();
  await expect(page.getByRole('heading', { name: 'Rulesets deleted here' })).toBeVisible();
  expect(own.sets).toEqual([]);
  await check(page, `${ui}-rule-removed`);
  await page.getByRole('button', { name: 'Make “Keep main safe” again' }).click();
  await expect(line(page, 'Force push')).toHaveText('Force pushAllowedNot allowed');
  // What says that it was deleted offers the same.
  await dialog(page).locator('footer').getByRole('button', { name: 'Restore' }).click();
  await expect(page.getByText('“Keep main safe” is back')).toBeVisible();
  expect(own.sets.map((set) => set.rules)).toEqual([[{ type: 'non_fast_forward' }]]);
  await expect(page.getByRole('heading', { name: 'Rulesets deleted here' })).toHaveCount(0);
});

test('the older protection says what a ruleset repeats', async ({ page, world, outside, ui }) => {
  const { rules } = outside.hub;
  rules.own.add({ name: 'Keep main safe', rules: [{ type: 'non_fast_forward' }] });
  rules.older.branchProtectionRule = { pattern: 'main', isAdminEnforced: true, allowsForcePushes: false, allowsDeletions: false };
  await open(page, world, [shop(world).repo]);
  await openRules(page);
  await expect(page.getByText('A ruleset demands these as well')).toContainText('force');
  await expect(page.getByRole('link', { name: /Convert it to a ruleset on GitHub/ })).toHaveAttribute('href', 'https://github.com/ann/shop/settings/branches');
  await check(page, `${ui}-rule-older`);
});

test('fits everywhere', async ({ page, world, outside, ui }) => {
  test.slow();
  const { own } = outside.hub.rules;
  own.people = ['ann'];
  own.add(odd());
  await open(page, world, [shop(world).repo]);
  for (const look of [
    { language: 'de', scheme: 'dark', width: 1360, section: 'Branch-Schutz', change: 'Ändern', approvals: 'Wie viele Personen zustimmen müssen', next: 'Weiter', remove: 'Löschen' },
    { language: 'zh-CN', scheme: 'light', width: 1360, section: '分支保护', change: '修改', approvals: '要几个人批准', next: '下一步', remove: '删除' },
    { language: 'zh-CN', scheme: 'light', width: 860, section: '分支保护', change: '修改', approvals: '要几个人批准', next: '下一步', remove: '删除' },
    { language: 'de', scheme: 'light', width: 320, section: 'Branch-Schutz', change: 'Ändern', approvals: 'Wie viele Personen zustimmen müssen', next: 'Weiter', remove: 'Löschen' },
    { language: 'zh-CN', scheme: 'dark', width: 320, section: '分支保护', change: '修改', approvals: '要几个人批准', next: '下一步', remove: '删除' },
  ] as const) {
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize({ width: 1360, height: 860 });
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language: look.language });
    await page.reload();
    await openRules(page, look.section);
    await expect(page.getByRole('button', { name: look.change, exact: true })).toBeVisible();
    await page.getByRole('button', { name: look.change, exact: true }).click();
    await page.setViewportSize({ width: look.width, height: 860 });
    const name = `${look.language}-${look.scheme}-${look.width}`;
    await expect(dialog(page).getByLabel(look.approvals)).toBeVisible();
    await check(page, `${ui}-rule-form-${name}`);
    await dialog(page).getByLabel(look.approvals).selectOption('2');
    await dialog(page).getByRole('button', { name: look.next }).click();
    await expect(table(page)).toBeVisible();
    await check(page, `${ui}-rule-compare-${name}`);
    await page.setViewportSize({ width: 1360, height: 860 });
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: look.remove, exact: true }).click();
    await expect(table(page)).toBeVisible();
    await page.setViewportSize({ width: look.width, height: 860 });
    await check(page, `${ui}-rule-delete-${name}`);
    await page.keyboard.press('Escape');
  }
});
