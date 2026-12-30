import type { AiPolicy, Answered, AssistEvent, Chat, ChatContext, ChatMessage, ChatQuestion, ChatSummary, Consent, Project, ToolReason, Used } from '../api/types';
import type { Translate } from '../i18n';
import { keepsText } from '../lib/unsaved';

/** What the model has looked up so far, and what it wants to know. */
export interface Live {
  used: (Used & Partial<ToolReason>)[];
  asked: { id: string; question: ChatQuestion; answer?: Consent } | null;
}

/** Older refusals did not distinguish a program rule from a user's decision. */
export function toolResult(t: Translate, item: Live['used'][number], saved?: ToolReason | null) {
  const { outcome } = item;
  const { error, choices, detail } = saved ?? item;
  if (outcome === 'done') return { label: '' };
  let label = t(`task.outcome_${outcome}`);
  if (!error) return { label };
  if (outcome === 'refused') {
    if (error === 'ai_user_declined') label = t('error.ai_user_declined');
    if (error === 'ai_sensitive_file') label = t('looked.no_read');
  }
  const key = error === 'file_missing' || error === 'ai_sensitive_file' ? `looked.${error}` : `error.${error}`;
  const reason = t(key);
  // An unknown code or a message missing a required value cannot explain the result.
  if (reason === key || reason.includes('{{')) return { label };
  return {
    label,
    reason,
    choices: choices?.slice(0, 5),
    detail: item.server !== null && detail ? [...detail].slice(0, 300).join('') : undefined,
  };
}

interface Conversation {
  current: ChatSummary | null;
  messages: ChatMessage[];
}

interface View extends Conversation {
  answer: string | null;
  live: Live;
  /** Undefined before the first round, null when the provider did not report usage. */
  liveContext?: ChatContext | null;
  listed: boolean;
  /** Reload the list even if another view asked the question. */
  saved: number;
}

const NOTHING: Live = { used: [], asked: null };
const EMPTY: Conversation = { current: null, messages: [] };

interface Request {
  policy: AiPolicy;
  text: string;
  target: string | null;
  created: (id: string, untouched: string) => void;
  draft: (change: (old: string) => string) => void;
  write: (
    chat: string | null,
    show: (text: string) => void,
    signal: AbortSignal,
    hear: (event: AssistEvent) => void,
  ) => Promise<Answered | null>;
  changed: () => void;
  fail: (error: unknown, away: boolean) => void;
  /** Returns a way to take the notice back when it is no longer true. */
  tell: (what: 'waiting' | 'ready') => () => void;
}

interface Job {
  controller: AbortController;
  request: Request;
  before: Conversation;
  policy: AiPolicy;
  local?: boolean;
  told?: string;
}

/** One conversation per project in this window. A folder shares its project's
 * conversation, but the request still looks at the folder where it began. */
export class ChatAnswers {
  private view: View = { ...EMPTY, answer: null, live: NOTHING, listed: false, saved: 0 };
  private job: Job | null = null;
  private showing = false;
  private dismiss?: () => void;
  private choice = 0;
  private readonly views = new Set<() => void>();

  readonly read = () => this.view;
  readonly subscribe = (redraw: () => void) => {
    this.views.add(redraw);
    return () => void this.views.delete(redraw);
  };

  private put(change: Partial<View>) {
    this.view = { ...this.view, ...change };
    this.views.forEach((redraw) => redraw());
  }

  private clearNotice() {
    this.dismiss?.();
    this.dismiss = undefined;
  }

  visible(shown: boolean) {
    this.showing = shown;
    if (shown) this.clearNotice();
    // Changing views can unmount and mount the same conversation in one go.
    else queueMicrotask(() => this.waiting());
  }

  private waiting() {
    const job = this.job;
    const asked = this.view.live.asked;
    if (!job || !asked || asked.answer || this.showing || job.told === asked.id) return;
    job.told = asked.id;
    this.clearNotice();
    this.dismiss = job.request.tell('waiting');
  }

  readonly setListed = (listed: boolean) => {
    if (this.job) return;
    this.choice++;
    this.put({ listed });
  };

  readonly start = () => {
    if (this.job) return;
    this.choice++;
    this.put({ ...EMPTY, listed: false });
  };

  /** A slow read must not replace a later choice, even if a whole answer has
   * come and gone before the read finishes. */
  async open(load: () => Promise<Chat>) {
    if (this.job) return;
    const ticket = ++this.choice;
    const { messages, ...chat } = await load();
    if (ticket === this.choice) this.put({ current: { ...chat, messages: messages.length }, messages, listed: false });
  }

  changed(chat: ChatSummary) {
    if (this.view.current?.id === chat.id) this.put({ current: chat });
  }

  removed(id: string) {
    if (this.view.current?.id === id && !this.job) this.put(EMPTY);
  }

  async ask(request: Request) {
    const text = request.text.trim();
    if (!text || this.job || this.view.listed || request.target !== (this.view.current?.id ?? null)) return;
    this.choice++;
    const { current, messages } = this.view;
    const controller = new AbortController();
    const job = { controller, request, before: { current, messages }, policy: request.policy };
    this.job = job;
    const next: ChatMessage[] = [...messages, { speaker: 'user', text }];
    // A suggested question must not eat an unrelated draft.
    let untouched = '';
    request.draft((old) => {
      untouched = old === request.text ? '' : old;
      return untouched;
    });
    this.put({ messages: next, answer: '', listed: false });
    const show = (answer: string) => {
      if (this.job === job) this.put({ answer });
    };
    const hear = (event: AssistEvent) => {
      if (this.job === job) this.hear(job, event);
    };
    try {
      const reply = await request.write(current?.id ?? null, show, controller.signal, hear);
      if (this.job !== job) return;
      if (!reply) return this.giveBack(job);
      this.job = null;
      this.clearNotice();
      const { source, used, reasons, text } = reply;
      if (!current) request.created(reply.chat.id, untouched);
      this.put({
        current: reply.chat,
        messages: [...next, { speaker: 'assistant', text, source, used, reasons }],
        answer: null,
        live: NOTHING,
        liveContext: undefined,
        saved: this.view.saved + 1,
      });
      if (!this.showing) this.dismiss = request.tell('ready');
    } catch (error) {
      if (this.job !== job) return;
      this.giveBack(job);
      request.fail(error, !this.showing);
    }
  }

  private hear(job: Job, event: AssistEvent) {
    const { used, asked } = this.view.live;
    switch (event.type) {
      case 'model':
        job.local = event.local;
        if (!event.local && job.policy === 'local_only') this.stop();
        break;
      case 'tool':
        this.put({ live: { used: [...used, event.used], asked: null } });
        break;
      case 'tool_ended': {
        this.clearNotice();
        const { about, outcome, error, choices, detail } = event;
        const ended = used.map((item, at) =>
          at === used.length - 1 ? { ...item, about: about ?? item.about, outcome, error, choices, detail } : item,
        );
        this.put({ live: { used: ended, asked: null } });
        break;
      }
      case 'asks':
        if (asked?.id === event.id) return;
        this.put({ live: { used, asked: { id: event.id, question: event.question } } });
        this.waiting();
        break;
      case 'changed':
        job.request.changed();
        break;
      case 'context':
        this.put({ liveContext: event.context });
        break;
    }
  }

  /** Keep the button busy across remounts. The next question can arrive before
   * the previous POST returns. */
  async decide(id: string, answer: Consent, send: () => Promise<void>) {
    const { asked, used } = this.view.live;
    if (asked?.id !== id || asked.answer) return;
    this.put({ live: { used, asked: { ...asked, answer } } });
    try {
      await send();
    } catch (error) {
      if (this.view.live.asked?.id !== id) return;
      this.put({ live: { used, asked } });
      this.waiting();
      throw error;
    }
  }

  private giveBack(job: Job) {
    this.job = null;
    this.clearNotice();
    job.request.draft((old) => old || job.request.text);
    this.put({ ...job.before, answer: null, live: NOTHING, liveContext: undefined });
  }

  readonly stop = () => {
    if (!this.job) return;
    this.job.controller.abort();
    this.giveBack(this.job);
  };

  policy(next: AiPolicy) {
    const job = this.job;
    if (!job || job.policy === next) return;
    // 'ask' is also the initial state. Moving from local-only to 'ask' takes nothing away.
    const revoked = job.policy === 'allow' && next === 'ask';
    job.policy = next;
    if (revoked || (next === 'local_only' && job.local === false)) this.stop();
  }

  forget() {
    this.choice++;
    this.clearNotice();
    this.job?.controller.abort();
    this.job = null;
    this.put({ ...EMPTY, live: NOTHING, liveContext: undefined, answer: null, listed: false });
  }
}

const projects = new Map<string, ChatAnswers>();
keepsText(() => [...projects.values()].some((one) => one.read().answer !== null));

export function answersFor(home: string) {
  let answers = projects.get(home);
  if (!answers) {
    answers = new ChatAnswers();
    projects.set(home, answers);
  }
  return answers;
}

/** The project list stays mounted even while every assistant is closed. */
export function checkAnswers(list: Pick<Project, 'id' | 'ai_policy'>[]) {
  const policies = new Map(list.map((one) => [one.id, one.ai_policy]));
  for (const [id, answers] of projects) {
    const policy = policies.get(id);
    if (policy) answers.policy(policy);
    else {
      answers.forget();
      projects.delete(id);
    }
  }
}

export function stopAnswers() {
  projects.forEach((answers) => answers.stop());
}
