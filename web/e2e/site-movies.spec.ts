import type { Page } from '@playwright/test';
import { join } from 'node:path';
import { ago } from './atWork';
import { check } from './checks';
import { runs, stopAll, withHooks } from './holds';
import { talk } from './talks';
import { call, expect, openView, test } from './world';
import { film, type Camera } from './site-camera';
import { cleanFrame, conflictRepo, conflictResult, mergeChoice, openPlan, openShot, save, siteVariants, type Shot } from './site-scenes';

test.afterEach(stopAll);

async function record(page: Page, shot: Shot, name: string, story: (camera: Camera) => Promise<void>) {
  await cleanFrame(page, shot);
  const { video, cover } = await film(page, story);
  await check(page, `${name}-${shot.language}-${shot.theme}`);
  save(shot.file(name, 'webm'), video);
  save(shot.file(name, 'webp'), cover);
}

siteVariants((shot) => {
  test('plan', async ({ page, world }) => {
    await openShot(page, world, shot, [conflictRepo(world, shot)]);
    const main = await openPlan(page, shot);
    await record(page, shot, 'plan', async (camera) => {
      camera.hold(700);
      await camera.act(1_200, async () => {
        await camera.click(main);
        await mergeChoice(page, shot);
      });
      camera.hold(2_400);
      await camera.act(1_450, async () => {
        await camera.click(await mergeChoice(page, shot));
        await conflictResult(page, shot);
        await cleanFrame(page, shot);
      });
      camera.hold(1_000);
    });
  });

  test('board', async ({ page, world }) => {
    const text = (zh: string, en: string) => shot.words(zh, en);
    const repo = world.repo(text('纸间书店', 'paperback-shop'));
    const idea = text('到货时提醒我', 'Notify me when books are back');
    const day = ago(24 * 60).slice(0, 10);
    repo.write('TODO.md', `# ${text('待办', 'To do')}\n\n- [ ] ${text('整理书目分类', 'Organize the catalog')}\n- [ ] ${text('改善结账表单', 'Improve checkout')}\n`);
    repo.commit(text('初版书店', 'Start the book shop'));
    talk(world, repo, 'search', {
      title: `[WIP] ${text('加快搜索速度', 'Speed up search')}`,
      request: text('查一下哪些搜索最慢。', 'Find the slowest searches.'),
      day,
      steps: { [text('给书名加索引', 'Index book titles')]: true, [text('量一次时间', 'Measure search times')]: false },
    });
    talk(world, repo, 'covers', {
      title: `[review] ${text('深色封面预览', 'Dark cover previews')}`,
      request: text('调整深色模式下的封面亮度。', 'Adjust cover brightness in dark mode.'),
      reply: text('封面已调好，请看一下。', 'The covers are ready to review.'),
      day,
    });
    talk(world, repo, 'shipping', {
      title: `[done] ${text('满额包邮', 'Free shipping threshold')}`,
      request: text('满 99 元免邮。', 'Offer free shipping on orders over 50.'),
      reply: text('满额时会自动免邮。', 'Free shipping is applied automatically.'),
      day,
    });
    await openShot(page, world, shot, [repo]);
    await openView(page, shot.t('tab.board'));
    // board.spec.ts and BoardPane.tsx: each stage is a region, and CardFrame is a draggable list item.
    const lane = (stage: string) => page.getByRole('region', { name: shot.t(`board.stage_${stage}`), exact: true });
    const card = (stage: string, name: string) => lane(stage).getByRole('listitem')
      .filter({ has: page.getByRole('button', { name, exact: true }), visible: true });
    await expect(card('doing', text('加快搜索速度', 'Speed up search'))).toBeVisible();
    await expect(card('review', text('深色封面预览', 'Dark cover previews'))).toBeVisible();
    await expect(card('done', text('满额包邮', 'Free shipping threshold'))).toBeVisible();
    const input = page.getByRole('textbox', { name: shot.t('board.capture'), exact: true });
    const add = page.getByRole('button', { name: shot.t('board.add'), exact: true });
    await record(page, shot, 'board', async (camera) => {
      camera.hold(650);
      await camera.act(2_050, async () => {
        await camera.click(input);
        await camera.type(idea);
        await expect(input).toHaveValue(idea);
      });
      await camera.act(1_000, async () => {
        await camera.click(add);
        await expect(card('idea', idea)).toBeVisible();
      });
      camera.hold(550);
      await camera.act(1_950, async () => {
        await camera.drag(card('idea', idea), lane('doing'));
        await expect(card('doing', idea)).toBeVisible();
        await cleanFrame(page, shot);
      });
      camera.hold(1_000);
    });
  });

  test('ask', async ({ page, world }) => {
    withHooks(world);
    world.env.GIT_ALLOW_PROTOCOL = 'file';
    const name = shot.words('茶叶商店', 'tea-shop');
    const repo = world.repo(name);
    repo.write('catalog.yml', 'green-tea:\n  price: 18\n');
    repo.commit(shot.words('录入茶叶目录', 'Add the tea catalog'));
    repo.write('catalog.yml', 'green-tea:\n  price: 20\n');
    const remote = join(world.folder, 'origin.git');
    const fileOnly = ['-c', 'protocol.allow=never', '-c', 'protocol.file.allow=always'];
    repo.git('init', '-q', '--bare', remote);
    repo.git('remote', 'add', 'origin', remote);
    expect(repo.git('remote', 'get-url', '--push', 'origin')).toBe(remote);
    repo.git(...fileOnly, 'push', '-q', '-u', 'origin', 'main');

    // Hold settings come from holds.begin; each test has its own local checkout and hook.
    await openShot(page, world, shot, [repo]);
    for (const agent of ['claude', 'codex']) await call(page, 'PUT', `/plans/${agent}`, { watched: false, threshold: null });
    await call(page, 'PUT', '/agents/claude/hold', { on: true });
    const { projects } = await call(page, 'GET', '/projects');
    await call(page, 'PUT', `/projects/${projects[0].id}/hold`, { on: true });
    const subject = shot.words('更新茶叶价格', 'Update tea prices');
    // RequestWindow.tsx, Pictures.tsx and hold.spec.ts: command, preview and explicit approval.
    const operation = shot.t('operation_kind.push');
    const dialog = page.getByRole('dialog', { name: shot.t('rehearse.wants', { agent: 'Claude Code', operation }), exact: true });
    const agree = dialog.getByRole('button', { name: shot.t('request.go', { operation }), exact: true });
    const moment = (phase: 'before' | 'after') =>
      dialog.getByRole('button', { name: shot.t(`rehearse.${phase}`), exact: true });

    await record(page, shot, 'ask', async (camera) => {
      camera.hold(600);
      let told: ReturnType<typeof runs>['told'] | undefined;
      await camera.act(1_100, async () => {
        ({ told } = runs(world, repo, `git add -A && git commit -m '${subject}' && git push origin main`));
        void told.catch(() => undefined);
        await expect(dialog).toBeVisible({ timeout: 20_000 });
        // Wait for the preview's one automatic pass, then let the user override it.
        await expect(moment('after')).toHaveAttribute('aria-pressed', 'true');
        await expect(agree).toBeEnabled();
      });
      camera.hold(650);
      for (const phase of ['before', 'after'] as const) {
        await camera.act(900, async () => {
          await camera.click(moment(phase));
          await expect(moment(phase)).toHaveAttribute('aria-pressed', 'true');
        });
        camera.hold(550);
      }
      await camera.act(1_350, async () => {
        await camera.click(agree);
        expect((await told!).decision).toBe('allow');
        // The hook gives permission to the caller; it does not execute the command.
        repo.commit(subject);
        expect(repo.git('remote', 'get-url', '--push', 'origin')).toBe(remote);
        repo.git(...fileOnly, 'push', '-q', 'origin', 'main');
        expect(repo.git('--git-dir', remote, 'rev-parse', 'refs/heads/main')).toBe(repo.git('rev-parse', 'HEAD'));
        await expect(dialog).toBeHidden();
        // HistoryPane.tsx shows the committed subject. Its tab is one of the primary views.
        await camera.click(page.getByRole('tab', { name: shot.t('tab.history'), exact: true }));
        await expect(page.getByText(subject, { exact: true }).first()).toBeVisible();
        await cleanFrame(page, shot);
      });
      camera.hold(1_000);
    });
  });
});
