import { afterEach, expect, test, vi } from 'vitest';
import type { AiPolicy, Answered, AssistEvent, Chat, ChatContext, ChatMessage, ChatSummary } from '../src/api/types';
import { translate } from '../src/i18n';
import { hasUnsavedText } from '../src/lib/unsaved';
import { answersFor, checkAnswers, stopAnswers, toolResult } from '../src/logic/chatAnswers';
import { chatNotices } from '../src/logic/openAssistant';
import type { Notice } from '../src/logic/shell';

function pending<T>() {
  let finish!: (value: T) => void;
  let fail!: (error: Error) => void;
  const promise = new Promise<T>((resolve, reject) => {
    finish = resolve;
    fail = reject;
  });
  return { promise, finish, fail };
}

const summary = (id: string): ChatSummary => ({ id, title: id, archived: false, messages: 2, updated_at: '' });
const earlier = (text: string): ChatMessage[] => [{ speaker: 'user', text }];
const oldChat = (id: string, text: string): Chat => ({ ...summary(id), created_at: '', messages: earlier(text) });
const reply = (id: string): Answered => ({
  chat: summary(id),
  text: 'All done',
  source: { provider: 'custom', model: 'large', local: true, cost: 0, tokens: null },
  used: [],
});
const asks = (id: string): AssistEvent => ({
  type: 'asks', id, question: { kind: 'tool', server: 'Weather', tool: 'now', about: 'Berlin' },
});

function begin(id = 'shop', policy: AiPolicy = 'allow') {
  const answers = answersFor(id);
  const draft = { text: ' Why? ' };
  const stream = pending<Answered | null>();
  const notify = vi.fn((_notice: Omit<Notice, 'id'>) => 42);
  const dismiss = vi.fn();
  const fail = vi.fn(() => undefined);
  const changed = vi.fn();
  const write = vi.fn((_chat: string | null, _show: (text: string) => void, _signal: AbortSignal, _hear: (event: AssistEvent) => void) => stream.promise);
  const request = {
    text: draft.text,
    target: answers.read().current?.id ?? null,
    created: vi.fn(),
    policy,
    draft: (change: (old: string) => string) => { draft.text = change(draft.text); },
    write,
    changed,
    ...chatNotices({ id, name: id }, id, (key, values) => translate('en', key, values), { notify, dismiss, fail }),
  };
  const done = answers.ask(request);
  const [chat, show, signal, hear] = write.mock.calls[0]!;
  return { answers, stream, done, write, request, chat, signal, show, hear, notify, dismiss, fail, changed, draft };
}

afterEach(() => {
  checkAnswers([]);
  vi.unstubAllGlobals();
});

test('one answer per home, independent of other projects and of who watches it', async () => {
  const first = begin();
  const second = begin('other');
  const redraw = vi.fn();
  const leave = first.answers.subscribe(redraw);
  first.show('So');
  expect(redraw).toHaveBeenCalledOnce();
  leave();
  first.show('So far');
  first.hear({ type: 'tool', used: { tool: 'read_file', about: 'a', server: null, outcome: 'running' } });
  first.hear({ type: 'tool_ended', outcome: 'done' });
  first.hear({ type: 'changed' });
  expect(first.changed).toHaveBeenCalledOnce();
  const back = answersFor('shop');
  expect(back.read()).toMatchObject({ answer: 'So far', live: { used: [{ about: 'a', outcome: 'done' }] } });
  expect(redraw).toHaveBeenCalledOnce();
  await back.ask(first.request);
  expect(first.write).toHaveBeenCalledOnce();
  expect(second.answers.read().answer).toBe('');
  back.visible(true);
  first.stream.finish(reply('one'));
  second.stream.finish(reply('two'));
  await Promise.all([first.done, second.done]);
  expect(back.read().current?.id).toBe('one');
  expect(first.notify).not.toHaveBeenCalled();
  expect(second.notify).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({
    tone: 'ok', title: 'The answer for other is ready', action: expect.objectContaining({ label: 'View conversation' }),
  }));
  expect(second.answers.read().current?.id).toBe('two');
});

test('a tool error and the actual file name stay with their own rows during and after an answer', async () => {
  const { hear, answers, stream, done } = begin();
  const used = { tool: 'read_file', about: 'missing', server: null, outcome: 'running' } as const;
  const reason = { error: 'file_missing', choices: ['missing.ts'] };
  const found = { ...used, about: 'crates/domain/src/model.rs', outcome: 'done' } as const;
  hear({ type: 'tool', used });
  hear({ type: 'tool_ended', outcome: 'failed', ...reason });
  hear({ type: 'tool', used: { ...used, about: 'src/model.rs' } });
  hear({ type: 'tool_ended', outcome: 'done', about: found.about });
  expect(answers.read().live.used.map((item) => item.error)).toEqual(['file_missing', undefined]);
  expect(answers.read().live.used).toMatchObject([reason, found]);
  stream.finish({ ...reply('one'), used: [{ ...used, outcome: 'failed' }, found], reasons: [reason, null] });
  await done;
  expect(answers.read().live.used).toEqual([]);
  expect(answers.read().messages.at(-1)?.used?.[0]).not.toHaveProperty('error');
  expect(answers.read().messages.at(-1)?.reasons).toEqual([reason, null]);
});

test('only an explicit decision can be attributed to the user', () => {
  const t = (key: string) => translate('zh-CN', key);
  const git = { tool: 'propose_git', about: 'git add a', server: null, outcome: 'refused' } as const;
  expect(toolResult(t, git)).toEqual({ label: '被拒绝' });
  expect(toolResult(t, git, { error: 'ai_user_declined' })).toMatchObject({ label: '你没同意', reason: '你没同意' });
  expect(toolResult(t, { ...git, outcome: 'failed', error: 'ai_command_denied' }))
    .toMatchObject({ label: '失败', reason: '程序不允许这条命令' });
  const read = { ...git, tool: 'read_file', about: '.env' };
  expect(toolResult(t, read, { error: 'ai_sensitive_file' })).toMatchObject({ label: '不给读', reason: '这个文件不给读' });
  expect(toolResult(t, read, { error: 'unknown_future_code' })).not.toHaveProperty('reason');
  expect(toolResult(t, { ...read, outcome: 'done' }, { error: 'file_missing' })).not.toHaveProperty('reason');
});

test('file suggestions and text from a server stay short', () => {
  const t = (key: string) => translate('en', key);
  const read = { tool: 'read_file', about: 'src/model.rs', server: null, outcome: 'failed' } as const;
  const choices = ['1', '2', '3', '4', '5', '6'];
  expect(toolResult(t, read, { error: 'ai_ambiguous_path', choices }).choices).toEqual(choices.slice(0, 5));
  const error = { error: 'ai_tool_failed', detail: '😿'.repeat(301) };
  expect(toolResult(t, { ...read, server: 'Example' }, error).detail).toBe('😿'.repeat(300));
  expect(toolResult(t, read, error).detail).toBeUndefined();
});

test('a tool waits without answering, says so once and keeps the decision across visits', async () => {
  const { answers, hear, notify, dismiss } = begin();
  hear(asks('a'));
  expect(answers.read().live.asked?.answer).toBeUndefined();
  expect(notify).toHaveBeenCalledWith(expect.objectContaining({
    tone: 'attention', title: 'AI is waiting for your approval in shop', stays: true,
  }));
  answers.visible(true);
  expect(dismiss).toHaveBeenCalledWith(42);
  answers.visible(false);
  hear(asks('a'));
  await Promise.resolve();
  expect(notify).toHaveBeenCalledOnce();
  answers.visible(true);
  const post = pending<void>();
  const sent = answers.decide('a', 'once', () => post.promise);
  answers.visible(false);
  const again = vi.fn();
  await answers.decide('a', 'once', again);
  expect(again).not.toHaveBeenCalled();
  expect(answers.read().live.asked?.answer).toBe('once');
  hear({ type: 'tool_ended', outcome: 'done' });
  hear(asks('b'));
  post.finish();
  await sent;
  expect(notify).toHaveBeenCalledTimes(2);
  expect(answers.read().live.asked?.id).toBe('b');
  expect(answers.read().live.asked?.answer).toBeUndefined();
});

test('no alert while watching, even across a remount, until actually leaving a pending question', async () => {
  const { answers, hear, notify, dismiss } = begin();
  answers.visible(true);
  hear(asks('a'));
  answers.visible(false);
  answers.visible(true);
  await Promise.resolve();
  expect(notify).not.toHaveBeenCalled();
  answers.visible(false);
  await Promise.resolve();
  expect(notify).toHaveBeenCalledOnce();
  answers.stop();
  expect(dismiss).toHaveBeenCalledWith(42);
  expect(answers.read().live.asked).toBeNull();
});

test.each([true, false])('an error restores only an empty field and names the project when away, visible=%s', async (visible) => {
  const { answers, stream, draft, fail, done, notify } = begin();
  answers.visible(visible);
  expect(draft.text).toBe('');
  const error = new Error('offline');
  stream.fail(error);
  await done;
  expect(fail).toHaveBeenCalledExactlyOnceWith(error, undefined, visible ? undefined : 'shop');
  expect(notify).not.toHaveBeenCalled();
  expect(draft.text).toBe(' Why? ');
  expect(answers.read().messages).toEqual([]);

  const next = begin();
  next.draft.text = 'Another question';
  next.stream.fail(error);
  await next.done;
  expect(next.draft.text).toBe('Another question');
});

test('stopping and starting over ignores late text, events, failures and results', async () => {
  const first = begin();
  first.show('Half');
  first.answers.stop();
  expect(first.signal.aborted).toBe(true);
  expect(first.draft.text).toBe(' Why? ');
  const second = begin();
  second.draft.text = 'Still typing';
  second.answers.stop();
  expect(second.draft.text).toBe('Still typing');
  const last = begin();
  last.show('Third');
  first.show('First');
  first.hear(asks('late'));
  first.stream.finish(reply('first'));
  second.stream.fail(new Error('late'));
  await Promise.all([first.done, second.done]);
  expect(first.notify).not.toHaveBeenCalled();
  expect(second.fail).not.toHaveBeenCalled();
  expect(last.answers.read()).toMatchObject({ answer: 'Third', live: { asked: null }, current: null });
});

test('removal and revocation also stop a hidden request, including after initial consent', () => {
  const a = begin('shop', 'ask');
  const b = begin('other');
  checkAnswers([{ id: 'shop', ai_policy: 'ask' }, { id: 'other', ai_policy: 'allow' }]);
  expect(a.signal.aborted).toBe(false);
  checkAnswers([{ id: 'shop', ai_policy: 'allow' }]);
  expect(b.signal.aborted).toBe(true);
  expect(b.answers.read().answer).toBeNull();
  expect(answersFor('other').read().answer).toBeNull();
  a.hear(asks('consent'));
  checkAnswers([{ id: 'shop', ai_policy: 'ask' }]);
  expect(a.signal.aborted).toBe(true);
  expect(a.draft.text).toBe(' Why? ');
  expect(a.dismiss).toHaveBeenCalledWith(42);
});

test.each([true, false])('local only stops the cloud model, including a late model event, local=%s', (local) => {
  const a = begin();
  const b = begin('other');
  a.hear({ type: 'model', local });
  checkAnswers([{ id: 'shop', ai_policy: 'local_only' }, { id: 'other', ai_policy: 'local_only' }]);
  b.hear({ type: 'model', local });
  expect(a.signal.aborted).toBe(!local);
  expect(b.signal.aborted).toBe(!local);
});

test('updates wait for all answers, and leaving the page stops them all', async () => {
  vi.stubGlobal('document', { querySelectorAll: () => [] });
  expect(hasUnsavedText()).toBe(false);
  const a = begin();
  const b = begin('other');
  expect(hasUnsavedText()).toBe(true);
  a.stream.finish(reply('done'));
  await a.done;
  b.hear(asks('a'));
  expect(hasUnsavedText()).toBe(true);
  b.hear({ type: 'tool_ended', outcome: 'refused' });
  b.stream.finish(reply('second'));
  await b.done;
  expect(hasUnsavedText()).toBe(false);

  const c = begin();
  const d = begin('other');
  stopAnswers();
  expect(c.signal.aborted).toBe(true);
  expect(d.signal.aborted).toBe(true);
});

test.each(['during', 'after', 'stopped'])('an earlier conversation loaded %s cannot steal a turn', async (when) => {
  const answers = answersFor('shop');
  await answers.open(async () => oldChat('mine', 'First'));
  const load = pending<Chat>();
  const opening = answers.open(() => load.promise);
  const turn = begin();
  expect(turn.chat).toBe('mine');
  turn.show('Part');
  await answers.open(async () => oldChat('third', 'Third'));
  answers.start();
  if (when === 'stopped') answers.stop();
  if (when === 'after') {
    turn.stream.finish(reply('mine'));
    await turn.done;
  }
  load.finish(oldChat('other', 'Wrong'));
  await opening;
  if (when === 'during') {
    expect(answers.read().answer).toBe('Part');
    turn.stream.finish(reply('mine'));
    await turn.done;
  }
  expect(answers.read().current?.id).toBe('mine');
  const expected = when === 'stopped' ? ['First'] : ['First', 'Why?', 'All done'];
  expect(answers.read().messages.map((one) => one.text)).toEqual(expected);
});

test('the last deliberate choice wins, and a new conversation first gets its id with the answer', async () => {
  const answers = answersFor('shop');
  const load = pending<Chat>();
  const opening = answers.open(() => load.promise);
  answers.start();
  const turn = begin();
  expect(turn.chat).toBeNull();
  turn.stream.finish(reply('new'));
  await turn.done;
  await answers.open(async () => oldChat('mine', 'First'));
  load.finish(oldChat('other', 'Wrong'));
  await opening;
  expect(answers.read().current?.id).toBe('mine');
  expect(begin().chat).toBe('mine');
});

test('changing from local only to asking about cloud access leaves a local answer alone', () => {
  const turn = begin('shop', 'local_only');
  turn.hear({ type: 'model', local: true });
  checkAnswers([{ id: 'shop', ai_policy: 'ask' }]);
  expect(turn.signal.aborted).toBe(false);
});

test('refusing the initial permission restores the previous conversation without an alert', async () => {
  const answers = answersFor('shop');
  await answers.open(async () => oldChat('mine', 'First'));
  const turn = begin('shop', 'ask');
  turn.stream.finish(null);
  await turn.done;
  expect(turn.draft.text).toBe(' Why? ');
  expect(answers.read()).toMatchObject({ current: { id: 'mine' }, messages: earlier('First'), answer: null });
  expect(turn.notify).not.toHaveBeenCalled();
  expect(turn.fail).not.toHaveBeenCalled();
});

test('a late read from the list cannot replace the last chat chosen before a follow-up', async () => {
  const answers = answersFor('shop');
  const load = pending<Chat>();
  const first = answers.open(() => load.promise);
  await answers.open(async () => oldChat('mine', 'Mine'));
  load.finish(oldChat('other', 'Wrong'));
  await first;
  const turn = begin();
  expect(turn.chat).toBe('mine');
  turn.stream.finish(reply('mine'));
  await turn.done;
  expect(answers.read().messages.map((one) => one.text)).toEqual(['Mine', 'Why?', 'All done']);
});

test('history and stale send handlers cannot send to another conversation', async () => {
  const turn = begin();
  turn.stream.finish(reply('one'));
  await turn.done;
  expect(turn.request.created).toHaveBeenCalledWith('one', '');
  turn.answers.setListed(true);
  await turn.answers.ask({ ...turn.request, target: 'one' });
  await turn.answers.open(async () => oldChat('two', 'Other'));
  await turn.answers.ask({ ...turn.request, target: 'one' });
  await turn.answers.ask(turn.request);
  expect(turn.write).toHaveBeenCalledOnce();
  expect(turn.answers.read().messages).toEqual(earlier('Other'));
});

test('a suggested question leaves an unrelated draft intact', async () => {
  const turn = begin();
  turn.answers.stop();
  turn.draft.text = 'Something else';
  const next = turn.answers.ask(turn.request);
  expect(turn.draft.text).toBe('Something else');
  turn.stream.finish(reply('one'));
  await next;
  expect(turn.request.created).toHaveBeenCalledWith('one', 'Something else');
});

const reading = (total: number): ChatContext => ({
  provider: 'custom',
  model: 'large',
  total,
  breakdown: { looked_up: 0, conversation: 0, base: total, other: 0 },
  messages: 2,
  omitted: 0,
});

test.each(['stop', 'fail', 'no usage'])('live readings clear when the answer ends with %s', async (ended) => {
  const first = begin();
  first.hear({ type: 'context', context: reading(100) });
  first.stream.finish({ ...reply('one'), chat: { ...summary('one'), context: reading(100) } });
  await first.done;

  const next = begin();
  next.hear({ type: 'context', context: reading(165) });
  expect(next.answers.read().liveContext?.total).toBe(165);
  next.hear({ type: 'context', context: reading(200) });
  expect(next.answers.read().liveContext?.total).toBe(200);
  if (ended === 'no usage') {
    next.hear({ type: 'context', context: null });
    expect(next.answers.read().liveContext).toBeNull();
    next.stream.finish(reply('one'));
  } else {
    if (ended === 'stop') next.answers.stop();
    next.stream.fail(new Error('interrupted'));
  }
  await next.done;
  expect(next.answers.read().liveContext).toBeUndefined();
  expect(next.answers.read().current?.context?.total).toBe(ended === 'no usage' ? undefined : 100);
});
