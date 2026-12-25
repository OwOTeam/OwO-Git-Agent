import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { check, settled } from './checks';
import { expect, open, test as base } from './world';

const PLAN =
  '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80"><rect width="120" height="80" fill="teal"/></svg>';

/** Plays every website, as the proxy of the user would lead to it. */
const test = base.extend<{ asked: string[] }>({
  asked: async ({ world }, use) => {
    const asked: string[] = [];
    const server = createServer((request, response) => {
      asked.push(request.url!);
      const found = request.url === 'http://pictures.example/plan.svg';
      response.writeHead(found ? 200 : 404).end(found ? PLAN : 'nothing');
    });
    await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
    const url = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
    Object.assign(world.env, { HTTP_PROXY: url, http_proxy: url, NO_PROXY: '127.0.0.1,localhost', no_proxy: '127.0.0.1,localhost' });
    await use(asked);
    server.close();
  },
});

test('pictures from the internet are shown if the user wants them', async ({ page, world, asked, ui }) => {
  await page.setViewportSize({ width: 1360, height: 860 });
  const repo = world.repo('docs');
  repo.write('start.txt', 'one\n');
  repo.commit('docs: start');
  repo.write(
    'plan.md',
    '# Plan\n\n![Map](http://pictures.example/plan.svg)\n\n![Gone](http://pictures.example/gone.png)\n\n![Router](http://192.168.1.1/a.png)\n',
  );
  await open(page, world, [repo]);
  const note = (name: string) => page.getByText(`Picture from the internet, not loaded: ${name}`);
  const failed = (name: string) => page.getByText(`Picture from the internet could not be loaded: ${name}`);
  await expect(note('Map')).toBeVisible();
  await expect(note('Router')).toBeVisible();
  expect(asked).toEqual([]);

  const wanted = page.getByLabel('Show pictures from the internet');
  const change = async (on: boolean) => {
    await page.keyboard.press('Control+,');
    await wanted.scrollIntoViewIfNeeded();
    await expect(wanted).toBeChecked({ checked: !on });
    await wanted.click();
    await expect(wanted).toBeChecked({ checked: on });
    await settled(page);
    if (on) await check(page, `${ui}-online-pictures-setting`);
    await page.keyboard.press('Escape');
  };
  await change(true);
  const map = page.getByAltText('Map');
  await expect(map).toHaveJSProperty('naturalWidth', 120);
  await expect(map).toHaveRole('button');
  await expect(failed('Gone')).toBeVisible();
  await expect(failed('Router')).toBeVisible();
  await settled(page);
  await check(page, `${ui}-online-pictures`);

  // The service still has it, and never asked inside the network.
  await page.reload();
  await expect(map).toHaveJSProperty('naturalWidth', 120);
  await expect(failed('Gone')).toBeVisible();
  expect(asked.filter((address) => address.endsWith('/plan.svg'))).toHaveLength(1);
  expect(asked.filter((address) => !address.startsWith('http://pictures.example/'))).toEqual([]);

  await change(false);
  await expect(note('Map')).toBeVisible();
  await expect(map).toHaveCount(0);
});
