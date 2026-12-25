import { check, settled } from './checks';
import { expect, open, speak, test, useModel } from './world';

const PART = 'Der Zusammenführungsvorschlag betrifft die Zeichenkettenverarbeitungskomponente und die Rechnungsübersicht. ';

for (const [width, scheme] of [
  [1360, 'light'],
  [390, 'dark'],
] as const) {
  test(`the ground of an answer reaches as far as its words: ${width}px`, async ({ page, world, model, ui }) => {
    await page.setViewportSize({ width, height: 800 });
    await page.emulateMedia({ colorScheme: scheme });
    const repo = world.repo('shop');
    repo.write('a.txt', '1\n');
    await open(page, world, [repo]);
    await useModel(page, model);
    await speak(page, 'de');
    model.reply = `## Zuletzt geändert\n\n${PART.repeat(6)}\n\n${`- ${PART}\n`.repeat(8)}\nDas war alles.`;
    await page.getByRole('button', { name: 'KI fragen' }).click();
    const question = page.getByLabel('Deine Frage');
    for (const [at, words] of ['Was ist neu?', 'Und davor?'].entries()) {
      await question.fill(words);
      await question.press('Enter');
      // The next question waits until the answer is complete.
      await expect(page.getByText('Das war alles.')).toHaveCount(at + 1);
      await expect(page.getByRole('button', { name: 'Senden' })).toBeVisible();
    }
    await settled(page);
    // Every word lies on the ground, and the next question comes after it.
    const answers = page.locator(ui === 'glass' ? '[data-kind=inf]' : '.claim');
    await expect(answers).toHaveCount(2);
    for (const answer of await answers.all()) {
      const { ground, words } = await answer.evaluate((element) => {
        const range = document.createRange();
        range.selectNodeContents(element);
        return { ground: element.getBoundingClientRect().bottom, words: range.getBoundingClientRect().bottom };
      });
      expect(words).toBeLessThanOrEqual(ground);
    }
    await check(page, `${ui}-long-answer-${width}`);
  });
}
