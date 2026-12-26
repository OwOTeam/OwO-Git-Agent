import type { Page } from '@playwright/test';
import { check, colourOf, settled } from './checks';
import { widths } from './phones';
import { behind, pretend } from './slowly';
import { expect, open, speak, test, type World } from './world';

const card = (page: Page) => page.getByRole('region', { name: 'How far it is' });

function shop(world: World, name = 'shop') {
  const repo = world.repo(name);
  repo.write('a.txt', 'one\n');
  repo.commit('feat: start');
  behind(world, repo, '');
  repo.write('a.txt', 'two\n');
  repo.commit('feat: go on');
  return repo;
}

for (const scheme of ['light', 'dark'] as const) {
  test(`how far a push is can be seen in every state: ${scheme}`, async ({ page, world, ui }) => {
    test.slow();
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1360, height: 860 });
    await open(page, world, [shop(world), shop(world, 'website')]);
    const state = await pretend(page);
    const look = (name: string) => check(page, `${ui}-transfer-${name}-${scheme}`);
    const button = page.getByRole('button', { name: /^Push · / });

    await state.show({});
    await expect(card(page)).toContainText('Uploading to GitHub');
    await expect(card(page)).toContainText('45 MB uploaded');
    await expect(card(page)).toContainText('2.1 MB per second · at most about 36 sec left');
    await expect(card(page)).toContainText('3 commits, 214 files, at most about 120 MB');
    await expect(card(page)).toContainText('The largest is video.mp4, 80 MB');
    await expect(card(page).getByRole('listitem').filter({ hasText: 'Upload' })).toHaveAttribute('aria-current', 'step');
    await expect(button.locator('.ring')).toBeVisible();
    await look('running');

    // The limit was too low, so nothing is said about the rest.
    state.change({ bytes: 130_000_000 });
    await expect(card(page)).toContainText('130 MB uploaded');
    await expect(card(page)).not.toContainText('at most');

    state.change({ bytes: 45_000_000, speed: null, silent: 40, running: 61 });
    await expect(card(page)).toContainText('No data for 40 sec');
    await expect(card(page)).toContainText('GitHub is asked whether it has arrived');
    const stop = card(page).getByRole('button', { name: 'Stop pushing' });
    await settled(page);
    expect(await colourOf(stop)).toBe('orange');
    await look('slow');

    // A server that thinks is no reason to worry.
    state.change({ step: 'server', done: null, total: null });
    await expect(card(page)).toContainText('GitHub is working on it');
    await expect(card(page)).toContainText('Large files take longer');
    await expect(card(page).getByRole('button', { name: 'Stop', exact: true })).toBeVisible();
    await look('server');

    state.change({ stopping: true, can_stop: false, step: 'asking' });
    await expect(card(page)).toContainText('Asking GitHub whether it has arrived');
    await expect(card(page).getByRole('button', { name: 'Stop', exact: true })).toBeDisabled();

    // Small: the button says how much. Another click brings the card back.
    state.change({ stopping: false, can_stop: true, step: 'uploading', silent: 0, done: 107, total: 284, speed: 2_100_000 });
    await card(page).getByRole('button', { name: 'Shrink into the button' }).click();
    await expect(card(page)).toBeHidden();
    await expect(button).toHaveText('45 MB');
    await expect(button).toBeFocused();
    await look('small');
    await button.click();
    await expect(card(page)).toBeVisible();
    await expect(card(page).getByRole('button').first()).toBeFocused();
    await card(page).getByRole('button', { name: 'Hide this. It goes on' }).click();
    await expect(card(page)).toBeHidden();
    await expect(button).toHaveText('Push');

    // Several at once: a list, and one of them in detail.
    state.fresh();
    await state.show({}, { kind: 'fetch', step: 'downloading', load: null, bytes: 8_400_000, speed: 640_000, running: 13, silent: 45 });
    await expect(card(page)).toContainText('2 transfers are under way');
    // The last speed is no news if nothing comes.
    const website = card(page).getByRole('button', { name: /^website/ });
    await expect(website).toContainText('8.4 MB');
    await expect(website).not.toContainText('per second');
    await look('several');
    await website.click();
    await expect(card(page)).toContainText('No data for 45 sec');
    await expect(card(page)).toContainText('8.4 MB downloaded');
    await card(page).getByRole('button', { name: 'Show all' }).click();
    await expect(card(page).getByRole('button', { name: /^shop/ })).toBeVisible();

    // Two in one project: each has its own details, its own button, and can be stopped by itself.
    state.fresh();
    const fetching = { kind: 'fetch', step: 'waiting', load: null, bytes: null, speed: null, done: null, total: null } as const;
    await state.show({}, { ...fetching, project: state.projects[0] });
    await expect(card(page)).toContainText('2 transfers are under way');
    await expect(card(page).getByRole('button', { name: /^shop\s*Push · Uploading/ })).toBeVisible();
    await look('twice');
    await card(page).getByRole('button', { name: /^shop\s*Fetch · / }).click();
    await expect(card(page)).toContainText('Waiting for another operation');
    const stopped = page.waitForRequest('**/api/v1/transfers/*/stop');
    await page.route('**/api/v1/transfers/*/stop', (route) => route.fulfill({ status: 204 }));
    await card(page).getByRole('button', { name: 'Stop', exact: true }).click();
    expect((await stopped).url()).toContain(`/transfers/${state.idOf(1)}/stop`);
    await card(page).getByRole('button', { name: 'Shrink into the button' }).click();
    await expect(card(page)).toContainText('45 MB uploaded');

    // A check of the project may be silent for minutes. Nobody blames the network for it.
    state.fresh();
    await state.show({ step: 'hook', bytes: null, speed: null, done: null, total: null, silent: 45, running: 46 });
    await expect(card(page)).toContainText('Running the checks before the push');
    await expect(card(page)).toContainText('They can take a few minutes');
    await expect(page.locator('.transfer')).not.toHaveClass(/late/);
    await look('hook');

    // How it ended is said once, also after the page was opened again.
    state.fresh();
    const lost = { outcome: 'failed', ago: 1, error: 'git_network', detail: 'fatal: the remote end hung up unexpectedly', bytes: 45_000_000, updated: 0 } as const;
    await state.show({ end: lost, running: 24 });
    const failed = page.getByRole('alert').filter({ hasText: 'The push failed: the connection was lost' });
    await expect(failed).toContainText('45 MB uploaded');
    await expect(failed).toContainText('Nothing has changed on GitHub, and your commits are still here.');
    await look('failed');
    await page.reload();
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await expect(button.or(page.getByRole('button', { name: /^Push/ })).first()).toBeVisible();
    await expect(failed).toBeHidden();

    state.fresh();
    await state.show({ end: { outcome: 'done', ago: 1, error: null, detail: '', bytes: null, updated: 0 }, bytes: 118_000_000, running: 58 });
    await expect(page.getByRole('status').filter({ hasText: 'Pushed shop' })).toContainText('3 commits · 118 MB · took 58 sec');
    await look('done');

    // What came from the first remote stays, and only the second one starts again.
    state.fresh();
    const second = { ...lost, bytes: 8_400_000, updated: 1 };
    await state.show({ kind: 'fetch', load: null, bytes: 28_400_000, end: second });
    const half = page.getByRole('alert').filter({ hasText: 'The fetch failed: the connection was lost' });
    await expect(half).toContainText('8.4 MB downloaded');
    await expect(half).toContainText('1 remote was fetched completely. Nothing else has changed.');
    await look('second');
  });
}

for (const language of ['zh-CN', 'de', 'en'] as const) {
  test(`the card fits on small screens: ${language}`, async ({ page, world, ui }) => {
    await open(page, world, [shop(world), shop(world, 'a-project-with-quite-a-long-name-for-a-phone')]);
    await speak(page, language);
    const state = await pretend(page);
    const box = page.locator('.transfer');
    const late = { silent: 40, speed: null, running: 61 };
    const download = { kind: 'fetch', step: 'downloading', load: null, bytes: 8_400_000, speed: 640_000 } as const;
    for (const width of widths([1360, 390, 320])) {
      await page.setViewportSize({ width, height: width > 1000 ? 860 : 720 });
      const look = (name: string) => check(page, `${ui}-transfer-${name}-${width}-${language}`);
      state.fresh();
      await state.show({});
      await expect(box).toContainText('45');
      await look('running');
      state.change(late);
      await expect(box).toHaveClass(/late/);
      await look('slow');
      state.fresh();
      await state.show({}, download);
      await expect(box.locator('li')).toHaveCount(2);
      await look('several');
    }
  });
}
