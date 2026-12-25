import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { World } from './world';

// Stands in for the limits of subscriptions. No test asks the real programs.

export interface Limit {
  minutes: number;
  scope?: string;
  /** Minutes until the reset. */
  left: number;
  /** Minutes ago, and percent used. The last one is the newest. */
  read: [number, number][];
}

/** As the page writes it in English. With the day if it is not today, which happens at night. */
export const TIME = String.raw`(?:\w{3},? )?\d\d:\d\d\s[AP]M`;

const now = () => Math.floor(Date.now() / 1000);
const FIVE = 300;
const WEEK = 7 * 24 * 60;

/** As if the program had read this before it was started. */
export function limits(world: World, all: Partial<Record<'claude' | 'codex', Limit[]>>) {
  const folder = join(world.folder, 'home');
  mkdirSync(folder, { recursive: true });
  const keep = (name: string, content: object) => writeFileSync(join(folder, name), JSON.stringify({ schema_version: 1, content }));
  const each = (turn: (limit: Limit) => object) => Object.entries(all).map(([agent, list]) => [agent, list.map(turn)] as const);
  const same = ({ minutes, scope, left }: Limit) => ({ minutes, scope: scope ?? null, resets_at: now() + left * 60 });
  keep('paces.json', Object.fromEntries(each((limit) => ({ ...same(limit), readings: limit.read.map(([ago, used]) => [now() - ago * 60, used]) }))));
  const plans = each((limit) => ({ ...same(limit), used: limit.read.at(-1)![1] }));
  keep('plans.json', Object.fromEntries(plans.map(([agent, windows]) => [agent, { windows, checked_at: now() }])));
}

/** A program that says what the test tells it to. */
export function teller(world: World) {
  const program = join(world.folder, 'claude-tells');
  const signed = JSON.stringify({ loggedIn: true, authMethod: 'claude.ai' });
  writeFileSync(program, `#!/bin/sh\ncase "$1" in auth) echo '${signed}';; *) cat "$0.txt";; esac\n`, { mode: 0o755 });
  world.env.OWO_GIT_AGENT_CLAUDE = program;
  return (used: number, left: number) => {
    const limit = { kind: 'session', percent: used, resets_at: new Date((now() + left * 60) * 1000).toISOString(), scope: null };
    writeFileSync(`${program}.txt`, `${JSON.stringify({ type: 'assistant', message: { content: [] }, usage_report: { rate_limits: { limits: [limit] } } })}\n`);
  };
}

/** Enough: slowly, with a rest. */
export const CALM: Limit = { minutes: FIVE, left: 125, read: [[165, 3], [140, 9], [110, 13], [95, 20], [80, 20], [55, 24], [40, 28], [25, 31], [10, 34], [1, 36]] };
export const OTHER: Limit = { minutes: FIVE, left: 170, read: [[120, 2], [100, 6], [70, 12], [45, 14], [30, 18], [15, 21], [2, 24]] };
export const TIGHT: Limit = { minutes: FIVE, left: 100, read: [[190, 4], [150, 16], [120, 26], [90, 36], [60, 47], [43, 53], [20, 60], [1, 67]] };
/** Twice as fast since half an hour. */
export const ALARM: Limit = { minutes: FIVE, left: 100, read: [[190, 3], [160, 12], [130, 22], [100, 29], [70, 38], [44, 44], [30, 51], [15, 59], [1, 66]] };
export const PRESSING: Limit = { ...ALARM, left: 40, read: [[230, 3], [180, 16], [120, 35], [60, 63], [44, 72], [20, 84], [1, 93]] };
export const EMPTY: Limit = { ...ALARM, read: [[190, 10], [100, 60], [30, 90], [10, 100]] };
export const NEW: Limit = { minutes: FIVE, left: 292, read: [[3, 1]] };
export const WEEKLY: Limit = { minutes: WEEK, left: 3 * 24 * 60 + 200, read: [[5000, 2], [4000, 9], [2800, 21], [1500, 30], [1400, 31], [700, 38], [1, 44]] };
/** Nobody has been able to read it for an hour. */
export const OLD: Limit = { ...ALARM, read: ALARM.read.map(([ago, used]) => [ago + 60, used]) };

export const paces = (page: Page) => page.getByRole('region', { name: /^(Does the plan last\?|订阅额度够不够用|Reicht das Kontingent\?)$/ });
export const account = (page: Page, name: string) => paces(page).getByRole('group', { name, exact: true });
/** The line that is there as long as all is well. */
export const line = (page: Page) => page.locator('.pace-line');
