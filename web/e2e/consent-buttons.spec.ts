import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { stopAgents } from './agents';
import { check } from './checks';
import { permitCode, reader } from './sharing';
import { workshop } from './workshop';
import { call, expect, open, speak, test } from './world';

test.afterEach(stopAgents);

const buttons = (page: Page) => page.locator('dialog[open] :is(.window-f, .dialog__footer) > button');

/** The window has to be gone, or it would be taken for the next one, which has as many buttons. */
async function answer(page: Page, which: number) {
  await buttons(page).nth(which).click();
  await expect(buttons(page)).toHaveCount(0);
}

/** What an agent may do is decided with one look: the answers stand beside each other, whatever the language. */
for (const language of ['en', 'zh-CN', 'de'] as const) {
  test(`the answers about reading, sharing and asking share one line: ${language}`, async ({ page, world, ui }) => {
    world.env.OWO_GIT_AGENT_CLAUDE = join(import.meta.dirname, '../../crates/engine/tests/agents/claude');
    const repo = workshop(world);
    await open(page, world, [repo]);
    await call(page, 'GET', '/plans?refresh=true');
    await speak(page, language);
    const agent = await reader(page, world, repo);
    const inOneLine = async (name: string, count: number) => {
      await expect(buttons(page)).toHaveCount(count);
      for (const width of [1360, 860]) {
        await page.setViewportSize({ width, height: 860 });
        await check(page, `${ui}-answers-${name}-${language}-${width}`);
        // The classic interface keeps its narrower window, where the German words need two lines.
        if (ui !== 'glass') continue;
        const tops = await buttons(page).evaluateAll((all) => all.map((one) => Math.round(one.getBoundingClientRect().top)));
        expect(new Set(tops).size, `${name} at ${width}`).toBe(1);
      }
    };
    const talk = agent.use('talk', { arguments: { agent: 'claude', id: 'lead' } });
    await inOneLine('read', 3);
    // Refused, so nothing is kept for the questions that follow.
    await answer(page, 0);
    expect((await talk).failed).toBe(true);
    await permitCode(page, repo);

    const next = await reader(page, world, repo);
    const shared = next.use('talk', { arguments: { agent: 'claude', id: 'lead' } });
    await inOneLine('share', 3);
    await answer(page, 1);
    expect((await shared).failed).toBe(false);

    const asked = next.use('ask_talk', { arguments: { agent: 'claude', id: 'lead', question: 'Which notes are finished?' } });
    await inOneLine('ask', 3);
    await answer(page, 0);
    expect((await asked).failed).toBe(true);
  });
}
