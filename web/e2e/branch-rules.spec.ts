import type { Page } from '@playwright/test';
import { check } from './checks';
import type { Hub } from './hub';
import { rule } from './hub-rules';
import { test } from './outside';
import { shop } from './shop';
import { call, expect, open, openView } from './world';

const LONG = 'All checks on a computer with a rather long name (ubuntu-24.04, stable, everything switched on)';

/** Both kinds of protection, with something of everything. */
function protect({ rules }: Hub) {
  rules.protected = ['main'];
  rules.active = [
    rule('non_fast_forward'),
    rule('pull_request', { required_approving_review_count: 2, require_code_owner_review: true, required_review_thread_resolution: true }),
    rule('future_rule'),
    rule('required_status_checks', { required_status_checks: [{ context: 'build' }, { context: LONG }] }, 9),
    rule('commit_message_pattern', { operator: 'starts_with', pattern: '<b>feat</b>' }, 9),
  ];
  rules.resting = [{ id: 8, name: 'An idea for later', enforcement: 'disabled' }];
  rules.older.branchProtectionRule = { pattern: 'ma*', isAdminEnforced: false, allowsForcePushes: false, allowsDeletions: false, requiresLinearHistory: true };
}

const SECTION = { en: 'Protection', de: 'Branch-Schutz', 'zh-CN': '分支保护' };
const BRANCHES = { en: 'Branches on GitHub', de: 'Branches auf GitHub', 'zh-CN': 'GitHub 上的分支' };
type Speech = keyof typeof SECTION;

async function openRules(page: Page, language: Speech = 'en') {
  await openView(page, 'GitHub');
  await page.getByRole('button', { name: SECTION[language], exact: true }).click();
}

/** One ruleset, the older protection, or the list of what rests. */
const group = (page: Page, name: string) => page.locator('section, .card, .panel').filter({ has: page.getByRole('heading', { name, exact: true }) }).last();

test('shows both kinds of protection, and what it does not know', async ({ page, world, outside, ui }) => {
  const { repo } = shop(world);
  protect(outside.hub);
  await open(page, world, [repo]);
  await openRules(page);
  await expect(page.getByText('All of these groups apply to main at the same time.')).toBeVisible();
  const own = group(page, 'Keep main safe');
  await expect(own).toContainText('No force push');
  await expect(own).toContainText('a pull request that 2 people have approved');
  await expect(own).toContainText('Those responsible for the files have to approve, too');
  await expect(own).toContainText('All conversations in the pull request have to be resolved');
  await expect(own).toContainText('A rule that this program does not know: future_rule');
  await expect(own.getByRole('link', { name: 'Change on GitHub' })).toHaveAttribute('href', 'https://github.com/ann/shop/settings/rules/7');
  // Somebody else decides about these. What they wrote is only text.
  const club = group(page, 'Rules of the club');
  await expect(club).toContainText(`These checks have to pass: build, ${LONG}`);
  await expect(club).toContainText('The commit message has to begin with “<b>feat</b>”');
  await expect(club).toContainText('Only owners of the organization club can change this.');
  await expect(club.getByRole('link', { name: 'Change on GitHub' })).toHaveCount(0);
  const older = group(page, 'Older branch protection');
  await expect(older).toContainText('for branches named ma*');
  await expect(older).toContainText(/No merge commits\s*does not stop you/);
  await expect(older).toContainText(/No force push.*\s*may not stop you/);
  await expect(older.getByRole('link', { name: 'Convert it to a ruleset on GitHub' })).toHaveAttribute('href', 'https://github.com/ann/shop/settings/branches');
  await expect(group(page, 'Rulesets that are not in force')).toContainText(/An idea for later\s*switched off/);
  await check(page, `branch-rules-${ui}`);

  // Nothing was changed there.
  const changes = outside.hub.calls.filter((line) => /^(PUT|PATCH|DELETE|POST) /.test(line) && !line.startsWith('POST /graphql'));
  expect(changes).toEqual([]);

  await page.getByRole('list', { name: BRANCHES.en }).getByRole('button', { name: 'topic' }).click();
  await expect(page.getByText('Everybody who can push may also force-push topic or delete it.')).toBeVisible();
  await expect(page.getByRole('link', { name: 'Protect it on GitHub' })).toHaveAttribute('href', 'https://github.com/ann/shop/settings/rules');
  await check(page, `branch-rules-free-${ui}`);
});

test('an account without the right sees the rules, but no way to change them', async ({ page, world, outside, ui }) => {
  const { repo } = shop(world);
  const { rules } = outside.hub;
  rules.administrator = false;
  rules.protected = ['main'];
  rules.active = [rule('deletion')];
  rules.older.refUpdateRule = { pattern: 'main', allowsForcePushes: false, allowsDeletions: true, viewerCanPush: true };
  await open(page, world, [repo]);
  await openRules(page);
  await expect(group(page, 'Keep main safe')).toContainText('Only administrators of the repository can change this.');
  await expect(group(page, 'Keep main safe').getByRole('link', { name: 'See on GitHub' })).toHaveAttribute('href', 'https://github.com/ann/shop/rules/7');
  await expect(group(page, 'Older branch protection')).toContainText('GitHub tells this account only these.');
  await expect(page.getByText('Change on GitHub')).toHaveCount(0);
  await check(page, `branch-rules-reader-${ui}`);

  // Protected, but nobody says how: that is not the same as free.
  rules.active = [];
  rules.older.refUpdateRule = null;
  await page.reload();
  await openRules(page);
  await expect(page.getByText('does not tell this account how')).toBeVisible();
  await expect(page.getByText('Not protected')).toHaveCount(0);
});

test('nobody can delete the default branch, so nobody is warned about it', async ({ page, world, outside }) => {
  const { repo } = shop(world);
  outside.hub.rules.protected = [];
  await open(page, world, [repo]);
  await openRules(page);
  await expect(page.getByText('Everybody who can push may also force-push main. It is the default branch, so GitHub does not let anybody delete it.')).toBeVisible();
  await page.getByRole('list', { name: BRANCHES.en }).getByRole('button', { name: 'topic' }).click();
  await expect(page.getByText('Everybody who can push may also force-push topic or delete it.')).toBeVisible();
});

test('protected branches carry a mark in the list', async ({ page, world, outside, ui }) => {
  const { repo } = shop(world);
  outside.hub.rules.protected = ['main'];
  await open(page, world, [repo]);
  await openView(page, 'Branches and backups');
  const marks = page.getByTitle('main is protected on GitHub');
  // The one here is pushed there, so it counts as well.
  await expect(marks).toHaveCount(2);
  await check(page, `branch-rules-marks-${ui}`);
  expect(outside.hub.calls.filter((line) => line.includes('/branches/'))).toEqual([]);

  outside.hub.rules.silent = true;
  await page.reload();
  await openView(page, 'Branches and backups');
  await expect(page.getByText('Could not find out which branches are protected.')).toBeVisible();
  await expect(marks).toHaveCount(0);
});

test('says so if the plan has no such rules', async ({ page, world, outside, ui }) => {
  const { repo } = shop(world);
  outside.hub.rules.planless = true;
  await open(page, world, [repo]);
  await openView(page, 'Branches and backups');
  await expect(page.getByPlaceholder('For example feat/new-idea').first()).toBeVisible();
  await expect(page.getByText('Could not find out which branches are protected.')).toHaveCount(0);
  await openRules(page);
  await expect(page.getByText('Private repositories need a paid GitHub plan for branch protection.', { exact: true })).toBeVisible();
  await check(page, `branch-rules-plan-${ui}`);
});

const LOOKS = [
  { language: 'zh-CN', theme: 'light', width: 1360 },
  { language: 'de', theme: 'dark', width: 860 },
  { language: 'zh-CN', theme: 'dark', width: 390 },
  { language: 'de', theme: 'light', width: 320 },
] as const;

for (const { language, theme, width } of LOOKS) {
  test(`the rules fit: ${language}, ${theme}, ${width}px`, async ({ page, world, outside, ui }) => {
    const { repo } = shop(world);
    protect(outside.hub);
    await open(page, world, [repo]);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language, theme });
    await page.setViewportSize({ width, height: 860 });
    await page.reload();
    await openRules(page, language);
    await check(page, `branch-rules-list-${ui}-${language}-${width}`);
    // On a narrow screen the rules are behind the list.
    await page.getByRole('list', { name: BRANCHES[language] }).getByRole('button').first().click();
    await expect(page.getByText('future_rule')).toBeVisible();
    await check(page, `branch-rules-${ui}-${language}-${width}`);
    await page.getByRole('link', { name: 'An idea for later' }).scrollIntoViewIfNeeded();
    await check(page, `branch-rules-end-${ui}-${language}-${width}`);
  });
}
