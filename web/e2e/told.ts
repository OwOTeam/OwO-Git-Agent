import type { BrowserContext } from '@playwright/test';

/** What the program says by itself, and which would be in the way of tests about something else. */
export interface Tells {
  /** Which edition this is, at the start. */
  tellsEdition: boolean;
  /** That there is a new guide, once to whoever has used the program before. */
  tellsGuide: boolean;
  /** Whether to ask about cloud access to newly added projects. */
  asksOnAdd: boolean;
}

export async function keepQuiet(context: BrowserContext, { tellsEdition, tellsGuide, asksOnAdd }: Tells) {
  if (!asksOnAdd) await context.addInitScript(() => sessionStorage.setItem('owo-skip-added-consent', ''));
  if (!tellsEdition) await context.addInitScript(() => sessionStorage.setItem('owo-edition-seen', ''));
  if (tellsGuide) return;
  await context.addInitScript(() => {
    // What a test has watched stays as it is.
    if (!localStorage.getItem('owo-guide')) localStorage.setItem('owo-guide', '{"told":true}');
  });
}
