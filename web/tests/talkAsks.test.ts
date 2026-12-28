import { afterEach, expect, it, vi } from 'vitest';
import { translate } from '../src/i18n';
import { clearFinishedAsks } from '../src/logic/talkAsks';

const api = vi.hoisted(() => ({ remove: vi.fn() }));
vi.mock('../src/api/client', () => ({ api }));

const project = { id: 'p&project=other', name: 'Notes' };
const english: Parameters<typeof clearFinishedAsks>[2] = (key, values) => translate('en', key, values);

afterEach(() => api.remove.mockReset());

it('keeps the history when clearing is cancelled', async () => {
  const confirm = vi.fn().mockResolvedValue(false);
  expect(await clearFinishedAsks(project, confirm, english)).toBe(false);
  expect(confirm).toHaveBeenCalledWith(expect.objectContaining({
    title: 'Clear ended questions in Notes?',
    danger: true,
  }));
  expect(api.remove).not.toHaveBeenCalled();
});

it('clears only the confirmed project, with its id as data in the query', async () => {
  expect(await clearFinishedAsks(project, async () => true, english)).toBe(true);
  expect(api.remove).toHaveBeenCalledExactlyOnceWith('/agents/asks?project=p%26project%3Dother');
});
