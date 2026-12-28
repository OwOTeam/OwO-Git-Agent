import type { Page } from '@playwright/test';
import { check } from './checks';
import type { Hub } from './hub';
import { rule } from './hub-rules';
import { test } from './outside';
import { shop } from './shop';
import { agree, call, expect, open, openView, plan, sync, type Repo } from './world';

// Before a push, a merge or a rebase, the user hears what the rules on GitHub will say to it.

const dialog = (page: Page) => page.getByRole('dialog').last();
const PULL = rule('pull_request', { required_approving_review_count: 1, require_code_owner_review: true });

function sell(repo: Repo, file = 'price.txt') {
  repo.write(file, '5\n');
  repo.commit(`feat: ${file}`);
}

test('a push says which rule will stop it, and offers a new branch', async ({ page, world, outside, ui }) => {
  const { repo, bare } = shop(world);
  sell(repo);
  const { rules } = outside.hub;
  rules.active = [PULL, rule('required_status_checks', { required_status_checks: [{ context: 'build' }] }, 9), rule('non_fast_forward')];
  await open(page, world, [repo]);
  await sync(page, ui, 'Push');
  const blocked = dialog(page).locator('[data-verdict="blocked"]');
  await expect(blocked).toContainText('GitHub will stop this');
  await expect(blocked).toContainText('a pull request that 1 person has approved');
  await expect(blocked).toContainText('Those responsible for the files have to approve, too');
  await expect(blocked).toContainText('Unless an approved pull request already has them.');
  await expect(blocked.getByRole('link', { name: 'Keep main safe' })).toHaveAttribute('href', /^https:\/\/github\.com\/ann\/shop\/.*rules\/7$/);
  const maybe = dialog(page).locator('[data-verdict="maybe"]');
  await expect(maybe).toContainText('GitHub may stop this');
  await expect(maybe).toContainText('These checks have to pass: build');
  // Nothing is replaced, so this rule is not in the way.
  await expect(dialog(page)).not.toContainText('No force push');
  await check(page, `rules-ahead-push-${ui}`);

  await agree(page, 'New branch');
  await expect(dialog(page)).toContainText('Starts at the current commit');
  await dialog(page).getByRole('textbox').fill('feat/price');
  await agree(page, 'Next');
  await agree(page, 'Create and switch to feat/price');
  await expect.poll(() => repo.git('branch', '--show-current')).toBe('feat/price');
  expect(bare.git('log', '-1', '--format=%s', 'main')).toBe('feat: a menu');
});

test('the push stays possible, and an exception is told', async ({ page, world, outside, ui }) => {
  const { repo, bare } = shop(world);
  sell(repo);
  const { rules } = outside.hub;
  rules.active = [PULL];
  rules.bypass = 'always';
  await open(page, world, [repo]);
  await sync(page, ui, 'Push');
  await expect(dialog(page)).toContainText('The rules forbid this, but not for you: it will go through');
  await expect(dialog(page).getByRole('button', { name: 'New branch' })).toHaveCount(0);
  await agree(page, 'Cancel');

  // With an exception for pull requests only, a push is stopped as before.
  rules.bypass = 'pull_requests_only';
  await sync(page, ui, 'Push');
  await expect(dialog(page)).toContainText('GitHub will stop this');
  // The rules can have changed a moment ago, so the user decides.
  await agree(page, 'Push');
  await expect.poll(() => bare.git('log', '-1', '--format=%s', 'main')).toBe('feat: price.txt');
});

test('says so if GitHub does not tell its rules, and nothing if there are none', async ({ page, world, outside, ui }) => {
  const { repo } = shop(world);
  sell(repo);
  const { rules } = outside.hub;
  rules.silent = true;
  await open(page, world, [repo]);
  await sync(page, ui, 'Push');
  const unknown = 'Could not find out the rules on GitHub';
  await expect(dialog(page)).toContainText(unknown);
  await check(page, `rules-ahead-unknown-${ui}`);
  await agree(page, 'Cancel');

  rules.silent = false;
  rules.planless = true;
  await sync(page, ui, 'Push');
  await expect(dialog(page)).toContainText('Goes to the branch main');
  await expect(dialog(page)).not.toContainText(unknown);
  await expect(dialog(page).locator('[data-verdict]')).toHaveCount(0);
});

test('a merge names what the push after it will meet', async ({ page, world, outside, ui }) => {
  const { repo } = shop(world);
  repo.git('switch', '-q', '-c', 'idea');
  sell(repo, 'idea.txt');
  repo.git('switch', '-q', 'main');
  sell(repo);
  outside.hub.rules.active = [rule('required_linear_history')];
  await open(page, world, [repo]);
  await plan(page, ui, 'idea', 'main');
  const stopped = page.getByText('GitHub will stop the push of main afterwards: No merge commits');
  // Only on one of the two ways.
  await expect(stopped).toHaveCount(1);
  await expect(page.getByText('This step only happens on your computer.')).toBeVisible();
  await check(page, `rules-ahead-merge-${ui}`);
});

async function openPull(page: Page) {
  await openView(page, 'GitHub');
  await page.getByRole('button', { name: 'Pull requests', exact: true }).click();
  await page.getByRole('button', { name: /Bring in the new menu/ }).first().click();
}

test('a blocked pull request names what it lacks, and not what the rule says', async ({ page, world, outside, ui }) => {
  const { repo } = shop(world);
  const { hub } = outside;
  hub.pull.merge = 'BLOCKED';
  hub.rules.review = 'REVIEW_REQUIRED';
  hub.rules.opinions = [];
  const checks = [{ context: 'preview' }, { context: 'build' }];
  hub.rules.active = [PULL, rule('required_status_checks', { required_status_checks: checks }), rule('non_fast_forward')];
  await open(page, world, [repo]);
  await openPull(page);
  const blocked = page.locator('[data-verdict="blocked"]');
  const maybe = page.locator('[data-verdict="maybe"]');
  await expect(blocked).toContainText('Rules that are not met yet');
  await expect(blocked).toContainText('1 more person has to approve');
  // The other check has passed.
  await expect(blocked.getByText('These checks have to pass: build', { exact: true })).toBeVisible();
  await expect(blocked).not.toContainText('No force push');
  await expect(maybe).toContainText('Those responsible for the files have to approve');
  await check(page, `rules-ahead-pull-${ui}`);

  // One has approved, which is enough by number.
  hub.rules.opinions = ['APPROVED', 'COMMENTED'];
  await page.reload();
  await openPull(page);
  await expect(maybe).toContainText('Those responsible for the files have to approve');
  await expect(page.getByText('more person has to approve')).toHaveCount(0);

  hub.rules.bypass = 'pull_requests_only';
  await page.reload();
  await openPull(page);
  await expect(page.locator('[data-verdict="excepted"]')).toContainText('To merge without waiting for them, do it on GitHub.');
});

test('the older protection counts, and a part of it is called a part', async ({ page, world, outside, ui }) => {
  const { repo } = shop(world);
  sell(repo);
  const { rules } = outside.hub;
  rules.protected = ['main'];
  rules.older.branchProtectionRule = {
    pattern: 'main', isAdminEnforced: true, allowsForcePushes: true, allowsDeletions: true, requiresApprovingReviews: true, requiredApprovingReviewCount: 1,
  };
  await open(page, world, [repo]);
  await sync(page, ui, 'Push');
  const blocked = dialog(page).locator('[data-verdict="blocked"]');
  await expect(blocked).toContainText('a pull request that 1 person has approved');
  await expect(blocked.getByRole('link', { name: 'Older branch protection' })).toHaveAttribute('href', 'https://github.com/ann/shop/settings/branches');
  const part = 'GitHub does not tell this account all of its rules.';
  await expect(dialog(page)).not.toContainText(part);
  await agree(page, 'Cancel');

  rules.administrator = false;
  rules.older.branchProtectionRule = null;
  rules.older.refUpdateRule = { pattern: 'main', allowsForcePushes: true, allowsDeletions: true, requiredApprovingReviewCount: 1, viewerCanPush: true };
  await sync(page, ui, 'Push');
  const maybe = dialog(page).locator('[data-verdict="maybe"]');
  await expect(maybe).toContainText('a pull request that 1 person has approved');
  await expect(maybe.getByRole('button', { name: 'New branch' })).toBeVisible();
  await expect(maybe.getByRole('link')).toHaveCount(0);
  await expect(dialog(page)).toContainText(part);
  await check(page, `rules-ahead-part-${ui}`);
});

test('a push of several branches names each of them', async ({ page, world, outside, ui }) => {
  const { repo } = shop(world);
  repo.git('switch', '-q', '-c', 'topic', '--track', 'origin/topic');
  sell(repo, 'topic.txt');
  repo.git('switch', '-q', 'main');
  sell(repo);
  repo.git('config', 'push.default', 'matching');
  outside.hub.rules.active = [rule('update')];
  await open(page, world, [repo]);
  await sync(page, ui, 'Push');
  await expect(dialog(page)).toContainText('Push main, topic?');
  await expect(dialog(page)).toContainText(/Goes to these branches at \S*github\.com:ann\/shop\.git: main, topic/);
  const blocked = dialog(page).locator('[data-verdict="blocked"]');
  await expect(blocked).toHaveCount(1);
  await expect(dialog(page).locator('[data-copyable]').filter({ hasText: /^main$/ })).toBeVisible();
  await check(page, `rules-ahead-several-${ui}`);
});

test('a merge says when GitHub is still asked, and when that failed', async ({ page, world, ui }) => {
  const { repo } = shop(world);
  repo.git('switch', '-q', '-c', 'idea');
  sell(repo, 'idea.txt');
  repo.git('switch', '-q', 'main');
  sell(repo);
  let answer = () => {};
  const waiting = new Promise<void>((done) => (answer = done));
  await page.route('**/integrate/rules?*', async (route) => {
    await waiting;
    await route.abort();
  });
  await open(page, world, [repo]);
  await plan(page, ui, 'idea', 'main');
  await expect(page.getByText('Asking GitHub for its branch rules')).toBeVisible();
  // Nobody has to wait for it.
  await expect(page.getByRole('button', { name: 'Merge idea', exact: true })).toBeEnabled();
  answer();
  await expect(page.getByText('Whether they stop a push of main will only show then.')).toBeVisible();
  await expect(page.getByText('Asking GitHub for its branch rules')).toHaveCount(0);
});

function everything({ rules }: Hub) {
  const long = 'All checks on a computer with a rather long name (ubuntu-24.04, stable, everything switched on)';
  rules.names[7] = 'Rules for everything that customers can see, agreed upon in the spring';
  rules.active = [PULL, rule('required_signatures'), rule('required_status_checks', { required_status_checks: [{ context: long }] }, 9)];
}

const LOOKS = [
  { language: 'zh-CN', theme: 'light', width: 1360, push: /^推送/ },
  { language: 'de', theme: 'dark', width: 860, push: /^Push/ },
  { language: 'zh-CN', theme: 'dark', width: 390, push: /^推送/ },
  { language: 'de', theme: 'light', width: 320, push: /^Push/ },
] as const;

for (const { language, theme, width, push } of LOOKS) {
  test(`the rules in the question fit: ${language}, ${theme}, ${width}px`, async ({ page, world, outside, ui }) => {
    const { repo } = shop(world);
    sell(repo);
    everything(outside.hub);
    await open(page, world, [repo]);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language, theme });
    await page.setViewportSize({ width, height: 860 });
    await page.reload();
    const button = page.getByRole('button', { name: push });
    await expect(page.getByRole('tab').first()).toBeVisible();
    if (!(await button.first().isVisible())) {
      await page.getByRole('button', { name: /^(更多同步操作|Weitere Abgleich-Aktionen)/ }).click();
      await page.getByRole('menuitem', { name: push }).click();
    } else {
      await button.first().click();
    }
    const blocked = page.getByRole('dialog').last().locator('[data-verdict="blocked"]');
    await expect(blocked).toBeVisible();
    await check(page, `rules-ahead-${ui}-${language}-${width}`);
    await page.getByRole('dialog').last().locator('[data-verdict="maybe"]').scrollIntoViewIfNeeded();
    await check(page, `rules-ahead-end-${ui}-${language}-${width}`);
  });
}
