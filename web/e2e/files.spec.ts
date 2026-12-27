import type { Page } from '@playwright/test';
import { truncateSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { onPhone } from './phones';
import { diagram, film, pdf, png, pngWithDiagram, wav } from './samples';
import { check } from './checks';
import { expect, holdSaving, open, test, type Repo } from './world';

const put = (repo: Repo, file: string, content: Buffer | string) => writeFileSync(join(repo.path, file), content);
const choose = (page: Page, file: string) => page.getByRole('button', { name: file }).first().click();

/** Everything the browser complains about, such as something it had to block. */
function complaints(page: Page) {
  const found: string[] = [];
  page.on('console', (message) => {
    if (message.type() !== 'error') return;
    // A picture that a text mentions may be missing. That is no fault here.
    const missing = message.text().includes('404');
    // Chrome 158 and older also report what is blocked while the text is being
    // cleaned, before anything of it is on the page. `nothingRuns` looks there.
    const cleaning = message.text().includes('inline event handler');
    if (!missing && !cleaning) found.push(message.text());
  });
  page.on('pageerror', (error) => found.push(String(error)));
  return found;
}

/** No code of a file has run, and none of it has reached the page. */
async function nothingRuns(page: Page) {
  const [ran, handlers] = await page.evaluate(() => {
    const names = [...document.querySelectorAll('*')].flatMap((element) => element.getAttributeNames());
    return ['broken' in window, names.filter((name) => name.startsWith('on'))];
  });
  expect(ran).toBe(false);
  expect(handlers).toEqual([]);
}

test('a file that is too large says how large, and gives its MD5', async ({ page, world, ui }) => {
  const repo = world.repo('code');
  put(repo, 'film.mp4', '');
  truncateSync(join(repo.path, 'film.mp4'), 120_000_000);
  repo.commit('feat: film');
  truncateSync(join(repo.path, 'film.mp4'), 130_000_000);
  put(repo, 'server.log', 'line\n'.repeat(500_000));
  await open(page, world, [repo]);

  // Too long for the list of changes, but only one version.
  await choose(page, 'server.log');
  const facts = page.locator('.file-facts');
  await expect(facts).toHaveText(/Size2\.5 MB2,500,000 bytesMD5[0-9a-f]{32}$/);
  await check(page, `${ui}-too-large-one`);
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await facts.getByRole('button', { name: 'Copy MD5' }).click();
  await expect(page.getByText('Copied')).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toMatch(/^[0-9a-f]{32}$/);

  // Too large for the preview, before and after.
  await choose(page, 'film.mp4');
  await expect(facts).toHaveCount(2);
  await expect(facts.first()).toContainText(/Before.*120 MB120,000,000 bytesMD5[0-9a-f]{32}/);
  await expect(facts.last()).toContainText(/After.*130 MB130,000,000 bytesMD5[0-9a-f]{32}/);
  await page.emulateMedia({ colorScheme: 'dark' });
  await check(page, `${ui}-too-large-two`);
  await onPhone(page, { width: 390, height: 860 }, () => check(page, `${ui}-too-large-phone`));
});

test('changes a line where the difference is shown, and takes it back', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('sum.js', 'const a = 1;\nconst b = 2;\nshow(a + b);\n');
  repo.commit('feat: sum');
  repo.write('sum.js', 'const a = 1;\nconst b = 3;\nshow(a - b);\n');
  await open(page, world, [repo]);

  await page.getByRole('cell', { name: 'show(a - b);' }).dblclick();
  const field = page.getByLabel('Lines of the file');
  await expect(field).toBeFocused();
  await expect(field).toHaveValue('const a = 1;\nconst b = 3;\nshow(a - b);');
  // The cursor is at the start of the line that was clicked.
  await page.keyboard.press('End');
  await page.keyboard.type(' // fixed');
  await page.keyboard.press('Control+Enter');
  await expect(page.getByText('Saved in the file')).toBeVisible();
  expect(repo.read('sum.js')).toBe('const a = 1;\nconst b = 3;\nshow(a - b); // fixed\n');
  await expect(page.getByRole('cell', { name: 'show(a - b); // fixed' })).toBeVisible();
  // Saving is not staging.
  expect(repo.git('diff', '--cached')).toBe('');

  await page.getByRole('button', { name: 'Undo' }).click();
  await expect.poll(() => repo.read('sum.js')).toBe('const a = 1;\nconst b = 3;\nshow(a - b);\n');
});

test('edits new files and refuses to overwrite what changed elsewhere', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('kept.txt', '1\n');
  repo.commit('init');
  repo.write('kept.txt', '2\n');
  repo.write('new.txt', 'first\nsecond\n');
  await open(page, world, [repo]);
  await choose(page, 'new.txt');
  await page.getByRole('button', { name: 'Edit' }).click();
  const field = page.getByLabel('Lines of the file');
  await field.fill('first\nsecond, better\nthird');

  // Looking at another file keeps what was typed.
  await choose(page, 'kept.txt');
  await expect(field).toBeHidden();
  await choose(page, 'new.txt');
  await expect(field).toHaveValue('first\nsecond, better\nthird');

  repo.write('new.txt', 'changed in another program\n');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('The file changed in the meantime')).toBeVisible();
  await expect(field).toHaveValue('first\nsecond, better\nthird');
  expect(repo.read('new.txt')).toBe('changed in another program\n');

  repo.write('new.txt', 'first\nsecond\n');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('Saved in the file')).toBeVisible();
  expect(repo.read('new.txt')).toBe('first\nsecond, better\nthird\n');
});

test('what is typed while lines are being saved is kept', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('new.txt', 'first\n');
  await open(page, world, [repo]);
  await choose(page, 'new.txt');
  await page.getByRole('button', { name: 'Edit' }).click();
  const field = page.getByLabel('Lines of the file');
  await field.fill('first\nsecond');
  const letOn = await holdSaving(page);
  await page.keyboard.press('Control+Enter');
  await letOn.asked;
  await field.pressSequentially(' and more');
  letOn.now();
  await expect(page.getByText('Saved in the file')).toBeVisible();
  expect(repo.read('new.txt')).toBe('first\nsecond\n');
  await expect(field).toHaveValue('first\nsecond and more');
  await page.keyboard.press('Control+Enter');
  await expect(field).toBeHidden();
  expect(repo.read('new.txt')).toBe('first\nsecond and more\n');
});

test('a staged file can be edited as long as the folder holds the same', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', 'one\n');
  repo.commit('init');
  repo.write('a.txt', 'two\n');
  repo.git('add', '--all');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Edit' }).click();
  await page.getByLabel('Lines of the file').fill('three');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('Saved in the file, but not staged yet')).toBeVisible();
  expect(repo.git('show', ':a.txt')).toBe('two');
  expect(repo.read('a.txt')).toBe('three\n');
  await page.getByRole('list', { name: 'Staged', exact: true }).getByRole('button', { name: 'a.txt' }).first().click();
  await expect(page.getByRole('cell', { name: 'two' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Edit' })).toBeHidden();
});

test('shows Markdown as it reads, with its changes, and as source', async ({ page, world }) => {
  const found = complaints(page);
  const repo = world.repo('docs');
  put(repo, 'logo.png', png(80, 40, [255, 255, 255]));
  repo.write('guide.md', '# Guide\n\nThe service listens on port 7421 by default.\n\n- one\n- two\n\n![logo](logo.png)\n');
  repo.commit('docs: guide');
  repo.write(
    'guide.md',
    '# Guide\n\nThe service listens on port 8080 by default.\n\n- one\n- two\n- three\n\n![logo](logo.png)\n\n' +
      '![spy](https://example.com/spy.png)\n\n<img src=x onerror="window.broken = 1"><script>window.broken = 1</script>\n\n[bad](javascript:window.broken=1)\n',
  );
  await open(page, world, [repo]);
  await expect(page.getByRole('heading', { name: 'Guide' }).last()).toBeVisible();
  await expect(page.locator('.md-cell--before mark')).toHaveText('7421');
  await expect(page.locator('.md-cell--after mark')).toHaveText('8080');
  // One new point does not mark the whole list.
  await expect(page.locator('.md-row[data-type=added]').filter({ hasText: 'three' })).toHaveCount(1);
  await expect(page.locator('.md-row[data-type=same]').filter({ hasText: 'two' })).toHaveCount(1);
  await expect.poll(() => page.getByAltText('logo').last().evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(80);
  // Nothing from the file runs or is fetched from elsewhere.
  await expect(page.getByText('Picture from the internet, not loaded: spy')).toBeVisible();
  await expect(page.getByText('bad', { exact: true })).not.toHaveAttribute('href');
  await nothingRuns(page);

  await page.getByRole('button', { name: 'Source', exact: true }).click();
  await expect(page.getByRole('region', { name: 'Changes in guide.md' })).toContainText('![spy](https://example.com/spy.png)');
  await page.reload();
  // The choice is remembered.
  await expect(page.getByRole('region', { name: 'Changes in guide.md' })).toBeVisible();
  expect(found).toEqual([]);
});

test('compares diagrams by meaning', async ({ page, world }) => {
  const found = complaints(page);
  const repo = world.repo('plans');
  repo.write('shop.drawio', diagram.packed);
  repo.write('moved.drawio', diagram.before);
  put(repo, 'shop.drawio.png', pngWithDiagram(diagram.before));
  repo.commit('docs: plans');
  repo.write('shop.drawio', diagram.after);
  // Only scrolled and saved again: the text differs, the diagram does not.
  repo.write('moved.drawio', diagram.before.replace('<mxGraphModel ', '<mxGraphModel dx="500" '));
  put(repo, 'shop.drawio.png', pngWithDiagram(diagram.after));
  await open(page, world, [repo]);
  for (const file of ['shop.drawio.png', 'shop.drawio']) {
    await page.getByRole('button', { name: new RegExp(`${file.replaceAll('.', '\\.')}$`) }).first().click();
    const list = page.getByRole('region', { name: '5 changes in the diagram' });
    await expect(list.getByText('Changed: shape Pay → Pay online · text')).toBeVisible();
    await expect(list.getByText('New: shape Send')).toBeVisible();
    await expect(list.getByText('New: line Pay online → Send')).toBeVisible();
    await expect(list.getByText('Removed: shape Call the customer')).toBeVisible();
    await expect(list.getByText('Removed: line Order → Call the customer')).toBeVisible();
    const after = page.getByAltText(`${file} after the change`);
    expect(await after.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(200);
  }
  await page.getByRole('button', { name: 'moved.drawio' }).first().click();
  await expect(page.getByText('Nothing changed on this page.')).toBeVisible();
  await nothingRuns(page);
  expect(found).toEqual([]);
});

test('compares pictures side by side and on top of each other', async ({ page, world }) => {
  const repo = world.repo('art');
  put(repo, 'icon.png', png(120, 80, [255, 255, 255]));
  repo.write('mark.svg', '<svg xmlns="http://www.w3.org/2000/svg" width="60" height="60"><circle cx="30" cy="30" r="20"/></svg>');
  repo.commit('feat: art');
  put(repo, 'icon.png', png(160, 80, [220, 40, 40]));
  repo.write('mark.svg', '<svg xmlns="http://www.w3.org/2000/svg" width="60" height="60"><circle cx="30" cy="30" r="28"/></svg>');
  put(repo, 'broken.png', 'no picture');
  await open(page, world, [repo]);
  await choose(page, 'icon.png');
  await expect(page.getByText('120 × 80')).toBeVisible();
  await expect(page.getByText('160 × 80')).toBeVisible();
  // There is no text to look at.
  await expect(page.getByRole('button', { name: 'Source', exact: true })).toBeHidden();
  await page.getByRole('button', { name: 'Slider' }).click();
  await page.getByLabel('How much of the new version is shown').fill('100');
  await expect(page.locator('.layers img').last()).toHaveCSS('clip-path', 'inset(0px 0% 0px 0px)');
  await page.getByRole('button', { name: 'Difference' }).click();
  await expect(page.getByText('Black is the same in both')).toBeVisible();

  await choose(page, 'mark.svg');
  await expect(page.getByAltText('mark.svg after the change')).toBeVisible();
  await page.getByRole('button', { name: 'Source', exact: true }).click();
  await expect(page.getByRole('region', { name: 'Changes in mark.svg' })).toContainText('r="28"');

  await choose(page, 'broken.png');
  await expect(page.getByText('This file cannot be shown')).toBeVisible();
});

test('plays sound and film', async ({ page, world }) => {
  const repo = world.repo('media');
  put(repo, 'tone.wav', wav(440));
  repo.commit('feat: tone');
  put(repo, 'tone.wav', wav(880));
  await open(page, world, [repo]);
  await expect(page.locator('audio')).toHaveCount(2);
  await expect(page.getByText('0:01 · 8 kB')).toHaveCount(2);

  put(repo, 'clip.webm', await film(page, 8));
  await page.reload();
  await choose(page, 'clip.webm');
  await expect(page.getByText('64 × 48')).toBeVisible();
});

test('finds the pages of a document that look different', async ({ page, world }) => {
  const found = complaints(page);
  const workers: string[] = [];
  page.on('worker', (worker) => workers.push(worker.url()));
  const repo = world.repo('papers');
  put(repo, 'offer.pdf', pdf(['Cover', 'Price: 100', 'Terms']));
  repo.commit('docs: offer');
  // One page more in front: the others still find their partners.
  put(repo, 'offer.pdf', pdf(['Cover', 'Summary', 'Price: 120', 'Terms']));
  await open(page, world, [repo]);
  await expect(page.getByText('2 pages look different')).toBeVisible();
  const pages = page.getByRole('combobox', { name: 'Page' });
  await expect(pages.getByRole('option')).toHaveText(['1', '2 · Changed', '3 · New', '4']);
  await expect(page.getByAltText('offer.pdf after the change')).toBeVisible();
  await page.getByRole('button', { name: 'Next page' }).click();
  await page.getByRole('button', { name: 'Next page' }).click();
  await expect(page.locator('figcaption').first()).toContainText('Page 3');
  await expect(page.locator('figcaption').last()).toContainText('Page 4');
  // Both versions share one, because it is large.
  expect(workers).toHaveLength(1);

  // Another document can still be opened after these were closed.
  put(repo, 'second.pdf', pdf(['Only page']));
  await choose(page, 'second.pdf');
  await expect(page.getByAltText('second.pdf after the change')).toBeVisible();
  expect(workers).toHaveLength(1);
  expect(found).toEqual([]);
});

test('previews files of past commits, also renamed and deleted ones', async ({ page, world }) => {
  const repo = world.repo('docs');
  repo.write('a.md', '# Title\n\nA paragraph that stays as it is, so that Git sees the new name.\n\nold words\n');
  repo.commit('docs: a');
  repo.git('mv', 'a.md', 'b.md');
  repo.write('b.md', '# Title\n\nA paragraph that stays as it is, so that Git sees the new name.\n\nnew words\n');
  repo.commit('docs: rename');
  repo.git('rm', '-q', 'b.md');
  repo.commit('docs: remove');
  await open(page, world, [repo]);
  await page.getByRole('tab', { name: 'History' }).click();
  await expect(page.getByRole('heading', { name: 'Title' })).toBeVisible();
  await page.getByRole('listitem').filter({ hasText: 'docs: rename' }).getByRole('button').click();
  await expect(page.locator('.md-cell--before mark')).toHaveText('old');
  await expect(page.locator('.md-cell--after mark')).toHaveText('new');
});
