import type { Locator, Page } from '@playwright/test';
import { check, colourOf } from './checks';
import { talk } from './talks';
import { expect, open, openView, speak, test, useModel, type World } from './world';

const lane = (page: Page, name: string) => page.getByRole('region', { name, exact: true });
const card = (place: Locator, title: string) => place.getByRole('listitem').filter({ hasText: title });
/** The label itself, not the words beside it. */
const label = (place: Locator, name: string) => place.locator('button.card-label').filter({ hasText: new RegExp(`^${name}$`) });
const titles = (place: Locator) => place.locator('.card-open');
const find = (page: Page) => page.getByRole('combobox', { name: 'Find cards' });

const LIST = [
  '# To do',
  '',
  '- [ ] Export as a spreadsheet',
  '- [ ] [!!api] Paging',
  '- [ ] [!docs-api] Describe the interface',
  '- [ ] [!!!] Log out everywhere',
  '',
].join('\n');

function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('TODO.md', LIST);
  repo.commit('docs: list');
  talk(world, repo, 'a', {
    title: '[WIP-!!backend] Single sign-on',
    request: 'Let customers sign in with their own accounts',
    steps: { 'Write the endpoint': true, 'Test it with two providers': false },
    day: '2026-12-12',
  });
  talk(world, repo, 'b', { title: '[done-archived] Mail service', request: 'Send mails through a queue', reply: 'The queue is there. It waits for ten minutes before it tries again.' });
  talk(world, repo, 'c', { title: '[done-api] User list', request: 'Sort the user list by last login', reply: 'Sorted.' });
  return repo;
}

async function board(page: Page, world: World) {
  const repo = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await expect(card(lane(page, 'In progress'), 'Single sign-on')).toBeVisible();
  return repo;
}

test('labels by hand stay after the next reading, and go into a file when asked to', async ({ page, world, ui }) => {
  const repo = await board(page, world);
  const signOn = card(lane(page, 'In progress'), 'Single sign-on');
  await signOn.locator('.card-open').click();
  const dialog = page.getByRole('dialog').last();
  const field = dialog.getByRole('textbox', { name: 'Add a label' });
  await field.fill('!!!customers');
  await field.press('Enter');
  await dialog.getByRole('button', { name: 'Add “api”' }).click();
  await dialog.getByRole('button', { name: 'Remove “backend”' }).click();
  await check(page, `${ui}-marks-card`);
  // What is still in the field counts, too.
  await field.fill('billing');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog).toBeHidden();
  await page.getByRole('button', { name: 'Read again' }).click();
  await page.reload();
  await openView(page, 'Board');
  await expect(signOn.locator('.card-label')).toHaveText(['!!!customers', 'api']);
  // Its importance is said as a word, and has a colour that no button has.
  await expect(signOn.getByRole('button', { name: /Most important\s*customers/ })).toBeVisible();
  expect(await colourOf(label(signOn, '!!!customers'))).toBe('red');
  expect(await colourOf(label(signOn, 'api'))).toBe('grey');
  await expect(signOn).toContainText('+1');

  // Some words stand for a column. They do not vanish without a word.
  await signOn.locator('.card-open').click();
  await field.fill('later');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByText('“later” stands for a status, so it cannot be a label')).toBeVisible();
  await expect(signOn).toContainText('+1');

  // For a line in a file, the change is shown first. It can stay out of the file.
  const paging = card(lane(page, 'Planned'), 'Paging');
  const mark = async (name: string) => {
    await paging.locator('.card-open').click({ button: 'right' });
    await page.getByRole('menuitem', { name: 'Labels and importance' }).click();
    await page.getByRole('textbox', { name: 'Add a label' }).fill(name);
    await page.getByRole('dialog').getByRole('button', { name: 'Save' }).click();
  };
  const question = page.getByRole('dialog').filter({ hasText: 'Write the labels into the file, too?' });
  await mark('lists');
  await expect(question).toContainText('- [ ] [!!api-lists] Paging');
  await check(page, `${ui}-marks-file`);
  await question.getByRole('button', { name: 'Cancel' }).click();
  expect(repo.read('TODO.md')).toBe(LIST);
  await page.getByRole('dialog').getByRole('button', { name: 'Save' }).click();
  await question.getByRole('radio', { name: 'Only keep them on the board' }).check();
  await question.getByRole('button', { name: 'Save' }).click();
  await expect(label(paging, 'lists')).toBeVisible();
  expect(repo.read('TODO.md')).toBe(LIST);

  await mark('web');
  await question.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByText('Line 4 of TODO.md is changed')).toBeVisible();
  expect(repo.read('TODO.md')).toBe(LIST.replace('[!!api] Paging', '[!!api-lists-web] Paging'));
  await page.getByRole('button', { name: 'Undo' }).last().click();
  await expect(paging).not.toContainText('+1');
  await expect(label(paging, 'lists')).toBeVisible();
  expect(repo.read('TODO.md')).toBe(LIST.replace('[!!api] Paging', '[!!api-lists] Paging'));
});

test('the important comes first, until the user moves something', async ({ page, world, model, ui }) => {
  await board(page, world);
  const planned = lane(page, 'Planned');
  const byWeight = ['Log out everywhere', 'Paging', 'Describe the interface', 'Export as a spreadsheet'];
  await expect(titles(planned)).toHaveText(byWeight);
  await expect(card(planned, 'Log out everywhere').getByRole('img', { name: 'Most important' })).toBeVisible();

  // Straight from the menu, and with the arrows.
  await card(planned, 'Export').locator('.card-open').click({ button: 'right' });
  await check(page, `${ui}-marks-menu`);
  await page.getByRole('menuitemradio', { name: 'More important' }).click();
  await expect(card(planned, 'Export').getByRole('img', { name: 'More important' })).toBeVisible();
  await expect(titles(planned).nth(3)).toHaveText('Describe the interface');

  // The first move begins with what was there, and says that the rule is over.
  const order = page.getByRole('combobox', { name: 'Order' });
  await expect(order).toHaveValue('weight');
  const before = await titles(planned).allTextContents();
  await card(planned, 'Describe the interface').dragTo(card(planned, 'Log out everywhere'), { targetPosition: { x: 30, y: 4 } });
  await expect(titles(planned)).toHaveText(['Describe the interface', ...before.slice(0, 3)]);
  await expect(order).toHaveValue('mine');
  await page.getByRole('button', { name: 'Undo' }).last().click();
  await expect(titles(planned)).toHaveText(before);
  await expect(order).toHaveValue('weight');

  const first = titles(planned).filter({ hasText: 'Log out everywhere' });
  await first.focus();
  await page.keyboard.press('Alt+ArrowDown');
  await expect(titles(planned).nth(1)).toHaveText('Log out everywhere');
  await expect(first).toBeFocused();
  await expect(page.getByText('“Log out everywhere” is now 2 of 4')).toBeAttached();
  await page.reload();
  await openView(page, 'Board');
  await expect(titles(planned).nth(1)).toHaveText('Log out everywhere');

  // A model proposes, and the user takes it over or not.
  await useModel(page, model);
  await openView(page, 'Board');
  model.reply = JSON.stringify({
    overview: 'Sign-in first.',
    cards: [{ title: 'Finish the sign-in', note: '', stage: 'planned', conversations: [1], replaces: [] }],
    order: [{ card: 'N1', reason: 'Customers are waiting for it' }],
  });
  await expect(order.locator('option')).toHaveCount(4);
  await page.getByRole('button', { name: 'Tidy up with AI' }).click();
  await expect(card(planned, 'Finish the sign-in')).toBeVisible();
  await expect(order).toHaveValue('mine');
  await order.selectOption('suggested');
  await expect(titles(planned).first()).toHaveText('Finish the sign-in');
  await expect(planned).toContainText('AI: Customers are waiting for it');
  await check(page, `${ui}-marks-advice`);
  await page.getByRole('button', { name: 'Use as my order' }).click();
  await expect(order).toHaveValue('mine');
  await expect(titles(planned).first()).toHaveText('Finish the sign-in');
});

test('one search finds cards wherever they are', async ({ page, world, ui }) => {
  await board(page, world);
  const archive = lane(page, 'Archive');
  // A label on a card is the shortest way.
  await label(card(lane(page, 'Planned'), 'Paging'), '!!api').click();
  await expect(page.getByText('3 of 7 cards')).toBeVisible();
  await expect(archive).toContainText('Archive 0/1');
  await expect(card(lane(page, 'Done'), 'User list')).toBeVisible();
  await expect(page.getByText('Export as a spreadsheet')).toHaveCount(0);
  await page.getByRole('button', { name: 'Remove “Label: api”' }).click();
  await expect(page.getByText('Export as a spreadsheet')).toBeVisible();

  // The key of the browser, and conditions while typing.
  await page.keyboard.press('ControlOrMeta+f');
  await expect(find(page)).toBeFocused();
  await page.keyboard.type('stage:pla');
  // The lists for the order and the groups have options, too.
  await expect(page.getByRole('listbox').getByRole('option')).toHaveText([/Column\s*Planned\s*4/]);
  await check(page, `${ui}-find-proposals`);
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(page.getByText('4 of 7 cards')).toBeVisible();
  await page.keyboard.type('paging');
  await expect(page.getByText('1 of 7 cards')).toBeVisible();
  await expect(card(lane(page, 'Planned'), 'Paging').locator('mark')).toHaveText('Paging');
  await page.keyboard.press('Escape');
  await expect(find(page)).toHaveValue('');
  await expect(page.getByText('Export as a spreadsheet')).toBeVisible();

  // What is folded up opens, and a card says where the words are.
  await find(page).fill('providers');
  await expect(card(lane(page, 'In progress'), 'Single sign-on')).toContainText('Open step: Test it with two providers');
  await find(page).fill('mail');
  await expect(card(archive, 'Mail service')).toBeVisible();

  // What was said is searched only on request.
  await find(page).fill('ten minutes');
  await expect(page.getByText('Nothing found')).toBeVisible();
  await check(page, `${ui}-find-nothing`);
  await page.getByRole('checkbox', { name: 'Search what was said, too' }).check();
  await expect(card(archive, 'Mail service')).toContainText('Said in the conversation:');
  await check(page, `${ui}-find-said`);
  await find(page).fill('Print Labels');
  await page.getByRole('button', { name: 'Note it as a new card' }).click();
  await expect(page.getByRole('textbox', { name: 'Note an idea' })).toHaveValue('Print Labels');
  await page.keyboard.press('Enter');
  await expect(card(lane(page, 'Ideas'), 'Print Labels')).toBeVisible();
  await expect(find(page)).toHaveValue('Print Labels');

  // Nobody should think that cards are lost: the search is gone after leaving.
  await find(page).fill('paging');
  await expect(page.getByText('1 of 8 cards')).toBeVisible();
  await openView(page, 'History');
  await openView(page, 'Board');
  await expect(find(page)).toHaveValue('');
  await expect(page.getByText('Export as a spreadsheet')).toBeVisible();
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360, tab: 'Board' },
  { language: 'zh-CN', scheme: 'dark', width: 1360, tab: '看板' },
  { language: 'de', scheme: 'light', width: 860, tab: 'Board' },
  { language: 'en', scheme: 'dark', width: 860, tab: 'Board' },
  { language: 'zh-CN', scheme: 'light', width: 320, tab: '看板' },
  { language: 'de', scheme: 'dark', width: 320, tab: 'Board' },
] as const;

for (const { language, scheme, width, tab } of LOOKS) {
  test(`labels and the search look right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = shop(world);
    await open(page, world, [repo]);
    await speak(page, language);
    await page.setViewportSize({ width, height: 900 });
    await openView(page, tab);
    await expect(page.locator('.card-label').first()).toBeVisible();
    const name = `${ui}-marks-${language}-${scheme}-${width}`;
    await check(page, `${name}-1`);
    await page.locator('.finder input').first().fill('s');
    await page.locator('.finder [role=option]').first().click();
    await page.locator('.finder input').first().fill('e');
    await page.locator('.finder input').first().press('Enter');
    await check(page, `${name}-2-found`);
    await page.locator('.card-open').first().click();
    await expect(page.getByRole('dialog')).toBeVisible();
    await check(page, `${name}-3-card`);
  });
}
