import { check } from './checks';
import { expect, open, test } from './world';

test('the glass can be clearer or more tinted, and stays so', async ({ page, world, ui }) => {
  test.skip(ui !== 'glass', 'only this interface has glass');
  await open(page, world, [world.repo('shop')]);
  const settings = async () => {
    await page.getByRole('button', { name: 'Settings', exact: true }).first().click();
    return page.getByRole('slider', { name: 'Glass' });
  };
  // How dense the layer is that lies on every piece of glass.
  const density = () => page.evaluate(() => Number(getComputedStyle(document.documentElement).getPropertyValue('--tinted')));
  const slider = await settings();
  // On a busy computer the glass would give way to solid colours by itself.
  await page.getByRole('group', { name: 'Motion' }).getByText('On', { exact: true }).click();
  await expect(slider).toBeEnabled();
  await expect(slider).toHaveValue('30');
  expect(await density()).toBe(0.3);
  await slider.press('Home');
  await expect.poll(density).toBe(0);
  await expect(slider).toHaveAttribute('aria-valuetext', '0% tinted');
  await check(page, 'glass-clear');
  await slider.press('End');
  await expect.poll(density).toBe(1);
  await check(page, 'glass-tinted');
  // What lies behind is blurred. The ground is drawn by `::before`, which could miss the filter of its glass.
  const filters = () => page.locator('.glass').evaluateAll((all) => all.map((one) => getComputedStyle(one, '::before').backdropFilter));
  expect((await filters()).filter((one) => !/blur|url/.test(one))).toEqual([]);
  await slider.press('ArrowLeft');
  await expect.poll(density).toBe(0.95);
  // It is there before the page is drawn, and nothing of it is sent.
  await page.reload();
  expect(await density()).toBe(0.95);
  const again = await settings();
  await expect(again).toHaveValue('95');
  // Without glass there is nothing to set, and it says why.
  await page.getByRole('group', { name: 'Motion' }).getByText('Off', { exact: true }).click();
  await expect(again).toBeDisabled();
  await expect(page.getByText('Solid, because motion is off.')).toBeVisible();
  await check(page, 'glass-off');
});
