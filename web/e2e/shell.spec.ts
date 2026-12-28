import type { Page } from '@playwright/test';
import type { TrayWords } from '../src/lib/desktop';
import { asks, started, works } from './lamps';
import { CALM, limits } from './limits';
import { desk } from './workshop';
import { check, settled } from './checks';
import { agree, call, expect, open, test, type World } from './world';

/** Stands for the window of `desktop/`, and remembers what the page told it. */
interface Fake {
  calls: [string, unknown][];
  outside: string[];
  focus: boolean;
  tell: (asked: object) => void;
}
type Shelled = Window & { fake: Fake };

async function inWindow(page: Page) {
  await page.addInitScript(() => {
    const calls: Fake['calls'] = [];
    const listeners = new Set<(asked: object) => void>();
    const note = (name: string) => (value?: unknown) => void calls.push([name, value]);
    const fake: Fake = {
      calls,
      outside: [],
      focus: true,
      tell: (asked) => listeners.forEach((listen) => listen(asked)),
    };
    Object.assign(window, {
      fake,
      owoDesktop: {
        platform: 'linux',
        ...Object.fromEntries(
          ['setColours', 'setTray', 'setClosing', 'close', 'heard', 'show'].map((name) => [name, note(name)]),
        ),
        onAsked: (listen: (asked: object) => void) => {
          listeners.add(listen);
          return () => listeners.delete(listen);
        },
      },
      Notification: class extends EventTarget {
        constructor(title: string, { body = '' }: { body?: string } = {}) {
          super();
          fake.outside.push([title, body].filter(Boolean).join(' | '));
        }
      },
    });
    document.hasFocus = () => fake.focus;
  });
}

const told = (page: Page, name: string) =>
  page.evaluate(
    (wanted) => (window as unknown as Shelled).fake.calls.filter(([call]) => call === wanted).map(([, value]) => value),
    name,
  );
/** The page needs a moment until it has said something, more so on a busy computer. */
const last = (page: Page, name: string) => expect.poll(async () => (await told(page, name)).at(-1));
const outside = (page: Page) => page.evaluate(() => (window as unknown as Shelled).fake.outside);
const tell = (page: Page, asked: object) =>
  page.evaluate((value) => (window as unknown as Shelled).fake.tell(value), asked);
const look = (page: Page, focus: boolean) =>
  page.evaluate((value) => void ((window as unknown as Shelled).fake.focus = value), focus);

function shared(world: World) {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  const remote = `${world.folder}/shop.git`;
  repo.git('clone', '-q', '--bare', '.', remote);
  repo.git('remote', 'add', 'origin', remote);
  repo.git('fetch', '-q');
  repo.git('branch', '-q', '--set-upstream-to=origin/main');
  return { repo, remote };
}

test('without the window there is no strip and nothing to set', async ({ page, world }) => {
  await open(page, world, [shared(world).repo]);
  await expect(page.locator('.winbar')).toHaveCount(0);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await expect(page.getByText('Window and messages')).toHaveCount(0);
});

test('the strip carries the title, and everything else lies below it', async ({ page, world, ui }) => {
  await inWindow(page);
  await open(page, world, [shared(world).repo]);
  const bar = page.locator('.winbar');
  await expect(bar).toHaveText(/^shop - OwO! Git Agent/);
  const looks = [
    { width: 1360, height: 860 },
    { width: 768, height: 860 },
    { width: 390, height: 700 },
  ];
  for (const size of looks) {
    await page.setViewportSize(size);
    await check(page, `${ui}-window-${size.width}`);
    const top = await page.locator('.app, .shell').evaluate((element) => element.getBoundingClientRect());
    expect([top.top, Math.round(top.bottom)]).toEqual([36, size.height]);
  }
  // The buttons that the window draws follow the theme.
  await page.setViewportSize(looks[0]!);
  await page.reload();
  await last(page, 'setColours').toMatchObject({
    background: expect.stringMatching(/^#[0-9a-f]{6}$/),
    symbols: expect.stringMatching(/^#[0-9a-f]{6}$/),
  });
  const light = (await told(page, 'setColours')).at(-1);
  await page.emulateMedia({ colorScheme: 'dark' });
  await last(page, 'setColours').not.toEqual(light);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByText('Window and messages').scrollIntoViewIfNeeded();
  await check(page, `${ui}-window-settings`);
});

for (const height of [860, 480]) {
  test(`whatever opens leaves the strip free: ${height}px`, async ({ page, world, ui }) => {
    await inWindow(page);
    await page.setViewportSize({ width: 1360, height });
    const { repo } = shared(world);
    repo.write('a.txt', '2\n');
    await open(page, world, [repo]);
    const strip = await page.locator('.winbar').evaluate((bar) => bar.getBoundingClientRect().bottom);
    /** Whatever lies on top is between the strip and the lower edge, however much is in it. */
    const free = async (name: string) => {
      const top = page.locator('dialog:modal, .context-menu:popover-open, .sheet:not([hidden])').last();
      await expect(top).toBeVisible();
      await settled(page);
      const box = (await top.boundingBox())!;
      expect(box.y, name).toBeGreaterThanOrEqual(strip);
      expect(box.y + box.height, name).toBeLessThanOrEqual(height);
      await check(page, `${ui}-strip-${name}-${height}`);
      await page.keyboard.press('Escape');
      await expect(top).toBeHidden();
    };
    await page.keyboard.press('Control+,');
    const settings = page.getByRole('dialog', { name: 'Settings', exact: true });
    for (const name of await settings.getByRole('tab').allTextContents()) {
      await settings.getByRole('tab', { name, exact: true }).click();
      await settled(page);
      await expect(page.getByRole('dialog')).toHaveCount(1);
      const box = (await settings.boundingBox())!;
      expect(box.y, name).toBeGreaterThanOrEqual(strip);
      expect(box.y + box.height, name).toBeLessThanOrEqual(height);
    }
    await free('settings');
    await page.getByRole('button', { name: 'Discard changes in a.txt' }).click();
    await free('question');
    await page.getByRole('treeitem', { name: 'a.txt' }).click({ button: 'right' });
    await free('menu');
    await page.getByRole('button', { name: 'Add projects' }).first().click();
    await free('projects');
  });
}

test('closing is asked for once and can be changed later', async ({ page, world, ui }) => {
  await inWindow(page);
  await open(page, world, [shared(world).repo]);
  await last(page, 'setClosing').toBeNull();
  const question = page
    .getByRole('dialog')
    .or(page.getByRole('alertdialog'))
    .filter({ hasText: 'What should closing the window do?' });
  await tell(page, { type: 'closing' });
  await tell(page, { type: 'closing' });
  await expect(question).toHaveCount(1);
  await check(page, `${ui}-window-closing`);
  await question.getByRole('button', { name: 'Cancel' }).click();
  expect(await told(page, 'close')).toEqual([]);
  await tell(page, { type: 'closing' });
  await question.getByRole('radio', { name: /Keep it in the tray/ }).check();
  await question.getByRole('button', { name: 'Close window' }).click();
  await expect.poll(() => told(page, 'close')).toEqual(['tray']);
  await last(page, 'setClosing').toBe('tray');
  expect((await call(page, 'GET', '/settings')).keep_in_tray).toBe(true);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByLabel('When the window is closed').selectOption('Quit');
  await last(page, 'setClosing').toBe('quit');
});

test('quitting ends the service with the window, and asks if something would be lost', async ({ page, world, ui }) => {
  await inWindow(page);
  // The service of the tests goes on, so that others can use it.
  let ended = 0;
  await page.route('**/api/v1/quit', async (route) => {
    ended += 1;
    await route.fulfill({ status: 204 });
  });
  let reasons = ['git', 'answers', 'tasks', 'terminals', 'text'];
  await page.route('**/api/v1/unfinished', (route) => route.fulfill({ json: { reasons } }));
  await open(page, world, [shared(world).repo]);
  const question = page.getByRole('dialog').or(page.getByRole('alertdialog')).filter({ hasText: 'Quit now?' });
  await tell(page, { type: 'quit' });
  for (const lost of ['Git is at work', 'the AI is writing', 'an agent is working on', 'in a terminal', 'not saved']) {
    await expect(question.getByText(lost)).toBeVisible();
  }
  await check(page, `${ui}-window-quitting`);
  // From the tray nobody would see it.
  expect(await told(page, 'heard')).toHaveLength(1);
  expect(await told(page, 'show')).toHaveLength(1);
  await question.getByRole('button', { name: 'Cancel' }).click();
  await expect(question).toHaveCount(0);
  expect([ended, await told(page, 'close')]).toEqual([0, []]);

  await tell(page, { type: 'quit' });
  await question.getByRole('button', { name: 'Quit', exact: true }).click();
  await expect.poll(() => told(page, 'close')).toEqual(['quit']);
  expect(ended).toBe(1);

  // Nothing to lose, nothing to ask: also right after choosing it for the first time.
  reasons = [];
  await tell(page, { type: 'closing' });
  const first = page.locator('dialog[open]').filter({ hasText: 'What should closing the window do?' });
  await first.getByRole('radio', { name: /Quit/ }).check();
  await first.getByRole('button', { name: 'Close window' }).click();
  await expect.poll(() => told(page, 'close')).toEqual(['quit', 'quit']);
  expect(ended).toBe(2);
});

test('a service that does not answer keeps nobody from quitting', async ({ page, world }) => {
  await inWindow(page);
  await open(page, world, [shared(world).repo]);
  await page.route('**/api/v1/{unfinished,quit}', () => new Promise(() => {}));
  await tell(page, { type: 'quit' });
  await expect.poll(() => told(page, 'close'), { timeout: 12_000 }).toEqual(['quit']);
});

test.describe('at the start', () => {
  test.use({ tellsEdition: true });

  test('the question about closing is not covered by the notice', async ({ page, world }) => {
    await inWindow(page);
    // The notice waits for the projects, as on a slow computer.
    let answer = () => {};
    const held = new Promise<void>((resolve) => (answer = resolve));
    await page.route(/\/api\/v1\/projects$/, async (route) => {
      await held;
      await route.continue();
    });
    await page.goto(await world.start());
    await expect(page.locator('main')).toBeVisible({ timeout: 20_000 });
    await tell(page, { type: 'closing' });
    const question = page.locator('dialog[open]').filter({ hasText: 'What should closing the window do?' });
    await expect(question).toBeVisible();
    const loaded = page.waitForResponse(/\/api\/v1\/projects$/);
    answer();
    await loaded;
    await question.getByRole('radio', { name: /Keep it in the tray/ }).check();
    await question.getByRole('button', { name: 'Close window' }).click();
    await expect.poll(() => told(page, 'close')).toEqual(['tray']);
    // Whoever brings the window back still reads it.
    await expect(page.getByRole('dialog', { name: 'OwO! Git Agent (Community)' })).toBeVisible();
  });
});

test('a pushed secret is told at once, also while somebody is looking', async ({ page, world }) => {
  await inWindow(page);
  const { repo, remote } = shared(world);
  repo.write('key.txt', `ghp_${'q7Rt2mZx9KpLw4VbN8sYc3HdF6gJ5TkP1aQe'}\n`);
  repo.commit('feat: key');
  repo.git('push', '-q', remote, 'main');
  repo.git('fetch', '-q');
  await open(page, world, [repo]);
  await expect.poll(() => outside(page), { timeout: 45_000 }).toHaveLength(1);
  const [message] = await outside(page);
  expect(message).toMatch(/^shop: a secret has to be replaced \| GitHub/);
  // It can be read on a locked screen.
  expect(message).not.toMatch(/key\.txt|ghp_/);
  await page.reload();
  await expect(page.locator('.leak-bar')).toBeVisible();
  expect(await outside(page)).toEqual([]);
});

test('tells about news only while nobody is looking', async ({ page, world }) => {
  await inWindow(page);
  const { repo, remote } = shared(world);
  const other = world.repo('other');
  await open(page, world, [repo, other]);
  await expect
    .poll(async () => (await told(page, 'setTray')).at(-1))
    .toMatchObject({ show: 'Show window', state: 'Nothing waits for you', waiting: 0, fetchUnavailable: undefined });

  const push = (text: string) => {
    const copy = `${world.folder}/copy-${text}`;
    repo.git('clone', '-q', remote, copy);
    repo.git(
      '-C',
      copy,
      '-c',
      'user.name=Bob',
      '-c',
      'user.email=bob@example.com',
      'commit',
      '-q',
      '--allow-empty',
      '-m',
      text,
    );
    repo.git('-C', copy, 'push', '-q');
  };
  push('one');
  await tell(page, { type: 'fetch' });
  await expect
    .poll(async () => (await told(page, 'setTray')).at(-1))
    .toMatchObject({ state: '1 project waits for you', waiting: 1 });
  expect(await outside(page)).toEqual([]);

  await look(page, false);
  push('two');
  await tell(page, { type: 'fetch' });
  await expect.poll(() => outside(page)).toEqual(['shop | 2 new commits to pull']);
  // What an action says in the window is said outside as well.
  await page.getByRole('button', { name: /^Pull/ }).first().click();
  await agree(page, 'Pull');
  await expect.poll(async () => (await outside(page)).length).toBe(2);

  // A link that is opened again leads to its project.
  const { projects } = await call(page, 'GET', '/projects');
  await tell(page, { type: 'open', project: projects.find((item: { name: string }) => item.name === 'other').id });
  await expect(page.locator('.winbar')).toHaveText(/^other - /);
});

test('the service knows of text that closing the window would lose', async ({ page, world }) => {
  await inWindow(page);
  const { repo } = shared(world);
  repo.write('new.txt', '1\n');
  await open(page, world, [repo]);
  const reasons = async () => (await call(page, 'GET', '/unfinished')).reasons;
  expect(await reasons()).toEqual([]);
  // This one comes back by itself, a question does not.
  await page.getByRole('textbox', { name: 'Commit message' }).fill('feat: half a thought');
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await settled(page);
  expect(await reasons()).toEqual([]);
  const question = page.locator('textarea:not([data-kept])').first();
  await question.fill('Why does');
  await expect.poll(reasons, { timeout: 30_000 }).toEqual(['text']);
  await question.fill('');
  await expect.poll(reasons, { timeout: 30_000 }).toEqual([]);
});

test('the tray opens the right desk, project and usage without losing a reply or draft', async ({ page, world }) => {
  await inWindow(page);
  limits(world, { codex: [CALM] });
  const [shop, notes] = [started(world, 'shop'), started(world, 'notes')];
  asks(world, notes);
  works(world, shop);
  await open(page, world, [shop, notes]);
  const rows = async () => ((await told(page, 'setTray')).at(-1) as TrayWords | undefined)?.rows ?? [];
  await expect.poll(async () => (await rows()).map(({ label }) => label), { timeout: 15_000 }).toEqual([
    'Waiting for your reply', 'notes: Which size shall the icons have?',
    'In progress', 'shop: Claude Code · Running “Try everything”',
    'Quota', 'Codex: 5 hours: 64% left',
  ]);
  const pick = async (prefix: string) =>
    tell(page, { type: 'tray', id: (await rows()).find(({ label }) => label.startsWith(prefix))!.id });
  await tell(page, { type: 'closing' });
  const question = page.locator('dialog[open]').filter({ hasText: 'What should closing the window do?' });
  await expect(question).toBeVisible();
  await pick('notes:');
  await expect(question).toBeVisible();
  await question.getByRole('button', { name: 'Cancel' }).click();
  await page.getByRole('button', { name: 'Add projects' }).first().click();
  const folder = page.getByRole('textbox', { name: 'Folder' });
  await folder.fill('not yet saved');
  await pick('notes:');
  await expect(folder).toHaveValue('not yet saved');
  await expect(page.locator('.winbar')).toHaveText(/^shop - /);
  await page.keyboard.press('Escape');
  await expect(folder).toBeHidden();

  await pick('notes:');
  await expect(page.getByRole('dialog', { name: 'Draw the icons' })).toBeVisible();
  await expect(page.locator('.winbar')).toHaveText(/^notes - /);
  await pick('shop:');
  await expect(desk(page, 'Repair the sorting')).toBeVisible();
  await pick('Codex:');
  await expect(page.getByRole('dialog').getByRole('tab', { name: 'Usage' })).toHaveAttribute('aria-selected', 'true');
  await pick('notes:');
  await expect(page.getByRole('dialog', { name: 'Draw the icons' })).toBeVisible();
});

test('the hidden window updates the tray with saved limits and the usual lamps', async ({ page, world }) => {
  await inWindow(page);
  await page.clock.install();
  limits(world, { codex: [CALM] });
  const shop = started(world, 'shop');
  works(world, shop);
  await open(page, world, [shop]);
  const labels = async () => ((await told(page, 'setTray')).at(-1) as TrayWords | undefined)?.rows.map((row) => row.label);
  await expect.poll(labels).toEqual(expect.arrayContaining(['In progress', 'Quota']));
  await page.evaluate(() => {
    Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  asks(world, shop);
  const saved = page.waitForRequest('**/api/v1/plans?refresh=false&cached=true');
  await page.clock.fastForward(300_000);
  await saved;
  await expect.poll(labels).toContain('shop: Which size shall the icons have?');
});
