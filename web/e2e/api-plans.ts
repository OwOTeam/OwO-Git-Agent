import type { Client } from './client';
import { expect } from './world';

/** What is left of the subscriptions, and the share that the user keeps back. */
export async function usePlans(api: Client) {
  await api.call('get', '/plans', { refresh: 'true' });
  await api.call('get', '/plans', { refresh: 'false', cached: 'true' });
  const plan = (body: object) => api.call('put', '/plans/{agent}', { agent: 'codex' }, body);
  const { reserve } = (await plan({ watched: true, threshold: 10, keep_week: 15 })).data;
  expect(reserve).toMatchObject({ minutes: 10080, left: 15, keep: 15, seen: false });
  expect((await plan({ seen_reset: reserve.resets_at, allow_until_reset: true })).data.allowed_until).toBe(reserve.resets_at);
  await plan({ allow_until_reset: false, stop_at_reserve: false });
  await plan({ keep_session: 15, keep_week: 8, stop_at_reserve: true });
}
