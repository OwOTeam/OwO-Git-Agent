import { availableParallelism } from 'node:os';
import { defineConfig } from '@playwright/test';
import type { Options } from './e2e/world';

export default defineConfig<Options>({
  // The same tests for both interfaces: a function may never exist in only one.
  projects: [
    { name: 'classic', use: { ui: 'classic' } },
    { name: 'glass', use: { ui: 'glass' } },
  ],
  testDir: 'e2e',
  fullyParallel: true,
  // Half of the computer, so that other work goes on while the tests run.
  workers: Math.min(8, Math.ceil(availableParallelism() / 2)),
  timeout: 60_000,
  expect: { timeout: 6_000 },
  outputDir: 'test-results',
  use: {
    // The installed browser, so that nothing has to be downloaded.
    channel: process.env.PLAYWRIGHT_CHANNEL ?? 'chrome',
    viewport: { width: 1360, height: 860 },
    locale: 'en-US',
    trace: 'retain-on-failure',
  },
});
