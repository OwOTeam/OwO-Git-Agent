import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, expect, test, vi } from 'vitest';
import { api, ApiError } from '../src/api/client';
import type { Settings } from '../src/api/types';
import { LanguageProvider } from '../src/i18n';
import * as changed from '../src/lib/changed';
import * as desktop from '../src/lib/desktop';
import { ShellProvider } from '../src/logic/shell';
import { useTalkSources, type TalkSources } from '../src/logic/talkSources';
import { ToolsProvider } from '../src/logic/tools';

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

test('only a saved conversation choice changes the board and announces success', async () => {
  vi.useFakeTimers();
  const settings = { read_codex: true, notify_done: true } as Settings;
  const onSettings = vi.fn();
  const message = vi.spyOn(desktop, 'tellOutside').mockImplementation(() => {});
  const announce = vi.spyOn(changed, 'announceTalks').mockReturnValue(true);
  vi.spyOn(api, 'get').mockResolvedValue(settings);
  vi.spyOn(api, 'put').mockRejectedValueOnce(new ApiError('io_failed')).mockResolvedValue({ ...settings, read_codex: false });

  let sources!: TalkSources;
  function Board() {
    sources = useTalkSources();
    return null;
  }
  const board = createElement(ToolsProvider, { children: createElement(Board) });
  const shell = createElement(ShellProvider, { settings, onSettings, onProjectChanged: async () => {}, children: board });
  renderToStaticMarkup(createElement(LanguageProvider, { language: 'en', children: shell }));

  await sources.change('codex', false);
  expect(onSettings.mock.calls.map(([state]) => state.read_codex)).toEqual([false, true]);
  expect(announce).not.toHaveBeenCalled();
  expect(message.mock.calls).toEqual([['A file could not be read or written']]);

  await sources.change('codex', false);
  expect(announce.mock.calls).toEqual([[false]]);
  expect(message).toHaveBeenLastCalledWith('Conversations with Codex are no longer read');
});
