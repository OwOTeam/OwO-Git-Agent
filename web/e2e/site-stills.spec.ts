import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stopAgents } from './agents';
import { permitCode, project, reader } from './sharing';
import { showDesks } from './workshop';
import { call, expect, open, openView, test } from './world';
import { assertAppearance, conflictResult, conflictRepo, mergeChoice, openPlan, openShot, siteVariants, still } from './site-scenes';
import { team } from './site-team';

test.afterEach(stopAgents);

siteVariants((shot) => {
  test('task', async ({ page, world }) => {
    // tasks.spec.ts uses these repository stand-ins, including its default Claude task.
    world.env.OWO_GIT_AGENT_CLAUDE = join(import.meta.dirname, '../../crates/engine/tests/agents/claude');
    const repo = world.repo(shot.words('笔记应用', 'notes-app'));
    repo.write('greeting.ts', "export const greeting = 'Hi';\n");
    repo.commit(shot.words('添加欢迎页', 'Add the welcome screen'));
    await openShot(page, world, shot, [repo]);
    const entry = await project(page, repo);
    await call(page, 'PUT', `/projects/${entry.id}`, { ...entry, ai_policy: 'allow', agent_policy: 'allow' });
    await call(page, 'PUT', '/plans/claude', { watched: false, threshold: null });
    await page.reload();
    await openView(page, shot.t('tab.tasks'));

    // NewTaskForm.tsx and taskBox.ts: choose the stand-in, then manual permission.
    const who = shot.t('task.who');
    await page.getByRole('button', { name: new RegExp(`^${who}: `) }).click();
    const model = page.getByRole('dialog', { name: who, exact: true })
      .getByRole('group', { name: shot.t('model.offers', { agent: 'Claude Code' }), exact: true });
    // ModelPanel lists the inherited choice first when there is one, otherwise the agent default.
    await model.getByRole('button').first().click();
    // The panel stays open for the effort. In languages with longer words it covers the next button.
    if (await model.isVisible()) await page.keyboard.press('Escape');
    await expect(model).toBeHidden();

    const permission = shot.t('task.permission');
    await page.getByRole('button', { name: new RegExp(`^${permission}: `) }).click();
    await page.getByRole('dialog', { name: permission, exact: true })
      .getByRole('button', { name: shot.t('task.permission_manual'), exact: true }).click();
    const title = shot.words('写一条友好的欢迎语', 'Write a friendly greeting');
    await page.getByRole('textbox', { name: shot.t('task.what'), exact: true }).fill(title);
    await page.getByRole('button', { name: shot.t('task.start_task'), exact: true }).click();
    // TaskView.tsx and tasks.spec.ts: stop at a real tool approval, before writing.
    const request = page.getByRole('alert').filter({ hasText: shot.t('task.asks', { agent: 'Claude Code' }) });
    await expect(request).toContainText('greeting.ts', { timeout: 20_000 });
    await expect(request.getByRole('button', { name: shot.t('task.allow'), exact: true })).toBeVisible();
    await still(page, shot, 'task');
  });

  // Merge and rebase beside each other. The film of the same page ends with the conflict.
  test('compare', async ({ page, world }) => {
    await openShot(page, world, shot, [conflictRepo(world, shot)]);
    await (await openPlan(page, shot)).click();
    await expect(await mergeChoice(page, shot)).toBeVisible();
    await still(page, shot, 'compare');
  });

  test('conflict', async ({ page, world }) => {
    await openShot(page, world, shot, [conflictRepo(world, shot)]);
    await (await openPlan(page, shot)).click();
    await (await mergeChoice(page, shot)).click();
    await conflictResult(page, shot);
    await still(page, shot, 'conflict');
  });

  test('secrets', async ({ page, world }) => {
    // Same recognized fake value as secrets.spec.ts, assembled only inside this temporary repo.
    const token = `ghp_${'q7Rt2mZx9KpLw4VbN8sYc3HdF6gJ5TkP1aQe'}`;
    const password = ['hunter2', 'kept', 'private'].join('-');
    const repo = world.repo(shot.words('云端配置', 'cloud-config'));
    repo.write('main.py', 'print(1)\n');
    repo.commit(shot.words('初始化配置', 'Initialize settings'));
    repo.write('main.py', `print(1)\nKEY = '${token}'\n`);
    repo.write('config.yaml', `database:\n  password: ${password}\n`);
    repo.write('.env', 'MODE=1\n');
    repo.git('add', '--all');

    await openShot(page, world, shot, [repo]);
    // Secrets.tsx, secrets.spec.ts and logic/changes.ts: the composer opens the blocked commit window.
    await page.getByLabel(shot.t('commit.message'), { exact: true }).fill(shot.words('配置预览环境', 'Configure the preview environment'));
    await page.getByRole('button', { name: shot.t('commit.button', { count: 3 }), exact: true }).click();
    const prompt = page.getByRole('dialog', { name: shot.t('secrets.title_commit'), exact: true });
    await expect(prompt).toContainText('ghp_…');
    await expect(prompt).toContainText('config.yaml');
    await expect(prompt.getByRole('button', { name: shot.t('secrets.commit'), exact: true })).toBeDisabled();
    // Check the whole viewport's text, since a dialog leaves its background visible.
    const exposed = await page.locator('body').evaluate(
      (body: HTMLBodyElement, values) => values.some((value) => body.innerText.includes(value)),
      [token, password],
    );
    expect(exposed, 'The fixture credentials must be redacted before capture').toBe(false);
    await still(page, shot, 'secrets');
  });

  test('share', async ({ page, world }) => {
    const { repo, lead } = team(world, shot);
    await open(page, world, [repo]);
    await permitCode(page, repo);
    await showDesks(page, shot.language, 'flat', lead);
    await assertAppearance(page, shot);
    const entry = await project(page, repo);
    const agent = await reader(page, world, repo);
    try {
      // talk-consent.spec.ts and RequestWindow.tsx: the first Codex look needs a separate answer.
      const reading = agent.use('talk', { arguments: { agent: 'claude', id: 'lead' } });
      void reading.catch(() => undefined);
      const prompt = page.getByRole('dialog', { name: shot.t('sharing.title', { project: entry.name }), exact: true });
      await expect(prompt).toContainText(lead, { timeout: 20_000 });
      await expect(prompt).toContainText('Codex');
      await expect(prompt.getByRole('button', { name: shot.t('sharing.only_once'), exact: true })).toBeEnabled();
      await still(page, shot, 'share');
    } finally {
      agent.quit();
    }
  });

  test('packages', async ({ page, world }) => {
    const name = shot.words('收银工具', 'checkout-tools');
    const repo = world.repo(name);
    // packages.spec.ts uses these locked npm and Cargo lists without a registry.
    const folder = join(import.meta.dirname, '../../crates/engine/tests/packages');
    for (const [path, sample] of [
      ['Cargo.toml', 'cargo-shop.toml'], ['Cargo.lock', 'cargo-shop.lock'],
      ['crates/till/Cargo.toml', 'cargo-till.toml'], ['web/package.json', 'npm-root.json'],
      ['web/package-lock.json', 'npm-3.json'], ['web/packages/till/package.json', 'npm-till.json'],
    ] as const) repo.write(path, readFileSync(join(folder, sample), 'utf8'));
    repo.commit(shot.words('锁定依赖包版本', 'Lock dependency versions'));
    await openShot(page, world, shot, [repo]);
    // packages.spec.ts and logic/sidebarMenus.ts: the project context menu opens the package tool.
    await page.getByRole('button', { name: new RegExp(`^${name}`) }).first().click({ button: 'right' });
    await page.getByRole('menuitem', { name: shot.t('packages.title'), exact: true }).click();
    const dialog = page.getByRole('dialog').last();
    // Packages.tsx renders the summary only after the local manifests have been read.
    await expect(dialog.locator('.packages__sum')).toContainText('18');
    await expect(dialog.getByRole('button', { name: /^esbuild/ })).toBeVisible();
    await still(page, shot, 'packages');
  });
});
