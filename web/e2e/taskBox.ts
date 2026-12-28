import { expect, type Locator, type Page } from '@playwright/test';

/** Opens the panel behind a button of the box for a task, such as "Permissions". */
export async function panel(page: Page, name: 'Permissions' | 'Afterwards' | 'Where it works' | 'Who does it' | 'Model'): Promise<Locator> {
  const open = page.getByRole('dialog', { name, exact: true });
  if (!(await open.count())) await page.getByRole('button', { name: new RegExp(`^${name}: `) }).click();
  await expect(open).toBeVisible();
  return open;
}

export const shut = async (page: Page, open: Locator) => {
  await page.keyboard.press('Escape');
  await expect(open).toHaveCount(0);
};

export async function permit(page: Page, name: string) {
  const open = await panel(page, 'Permissions');
  await open.getByRole('button', { name, exact: true }).click();
  await expect(open).toHaveCount(0);
}

export async function mayPush(page: Page) {
  const open = await panel(page, 'Permissions');
  await open.getByRole('switch', { name: 'May push' }).check();
  await shut(page, open);
}

export async function workIn(page: Page, name: 'Work in a separate folder' | 'Work in my folder') {
  const open = await panel(page, 'Where it works');
  await open.getByRole('button', { name, exact: true }).click();
  await expect(open).toHaveCount(0);
}

export async function runCheck(page: Page, command?: string, rounds?: string) {
  const open = await panel(page, 'Afterwards');
  await open.getByRole('switch', { name: 'Run a check' }).check();
  if (command !== undefined) await open.getByRole('textbox', { name: /^Command/ }).fill(command);
  if (rounds) await open.getByLabel('If it fails').selectOption(rounds);
  await shut(page, open);
}

/** Chooses a model of one of the agents. Without a name it is what the agent takes by itself. */
export async function pickModel(page: Page, agent: 'Claude Code' | 'Codex', name: string | RegExp = /^(Default|As in)/) {
  const open = await panel(page, 'Who does it');
  await open.getByRole('group', { name: `Models of ${agent}` }).getByRole('button', { name, exact: true }).first().click();
  await shut(page, open);
}
