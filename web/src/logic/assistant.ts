import { useEffect, useRef, useState } from 'react';
import { api } from '../api/client';
import type { Answered, AssistEvent, Chat, ChatMessage, ChatQuestion, ChatSummary, Consent, Project, Used } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import { useKept } from '../lib/kept';
import { useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

/** What the model has looked up so far, and what it wants to know. */
export interface Live {
  used: Used[];
  /** With the answer, once the user has given one. It stays until the model goes on. */
  asked: { id: string; question: ChatQuestion; answer?: Consent } | null;
}

const NOTHING: Live = { used: [], asked: null };

/** Questions about the project. The model looks things up by itself, and asks before it does anything. */
export function useAssistant(project: Project) {
  const { t, language } = useI18n();
  const { assist, ask: askUser, confirm, fail, notify } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/chats`;
  const chats = useResource(base, () => api.get<ChatSummary[]>(base));
  /** The conversation that goes on. `null` until the first answer. */
  const [current, setCurrent] = useState<ChatSummary | null>(null);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  // Leaving the project stops the answer. The question is still there when somebody comes back.
  const [question, setQuestion] = useKept(`question:${project.id}`, '');
  /** Text of the answer that is being written, or `null`. */
  const [answer, setAnswer] = useState<string | null>(null);
  const [live, setLive] = useState<Live>(NOTHING);
  /** The list of earlier conversations takes the place of the current one. */
  const [listed, setListed] = useState(false);
  const running = useRef<AbortController | null>(null);
  useEffect(() => () => running.current?.abort(), []);

  const ask = async (text: string) => {
    if (!text.trim() || answer !== null) return;
    const next: ChatMessage[] = [...messages, { speaker: 'user', text: text.trim() }];
    const controller = new AbortController();
    running.current = controller;
    setMessages(next);
    setQuestion('');
    setAnswer('');
    setLive(NOTHING);
    const onEvent = (event: AssistEvent) => {
      if (event.type === 'tool') setLive(({ used }) => ({ used: [...used, event.used], asked: null }));
      else if (event.type === 'tool_ended') {
        setLive(({ used }) => ({ used: used.map((item, at) => (at === used.length - 1 ? { ...item, outcome: event.outcome } : item)), asked: null }));
      } else if (event.type === 'asks') setLive(({ used }) => ({ used, asked: { id: event.id, question: event.question } }));
      else if (event.type === 'changed') announce(project.id);
    };
    // Without an answer the question goes back into the field.
    const giveBack = () => {
      setMessages(messages);
      setQuestion(text);
    };
    try {
      const body = { chat: current?.id ?? null, text: text.trim(), language };
      const reply = await assist<Answered>(project, 'chat', body, setAnswer, controller.signal, onEvent);
      if (reply) {
        setMessages([...next, { speaker: 'assistant', text: reply.text, source: reply.source, used: reply.used }]);
        setCurrent(reply.chat);
        void chats.reload();
      } else giveBack();
    } catch (error) {
      giveBack();
      fail(error);
    } finally {
      running.current = null;
      setAnswer(null);
      setLive(NOTHING);
    }
  };
  const decide = (consent: Consent) => {
    const { asked } = live;
    if (!asked || asked.answer) return Promise.resolve(false);
    return run(consent, async () => {
      await api.post(`/chat-questions/${asked.id}`, { consent });
      // The next question can be here already.
      setLive((now) => (now.asked?.id === asked.id ? { ...now, asked: { ...now.asked, answer: consent } } : now));
    });
  };
  const start = () => {
    setCurrent(null);
    setMessages([]);
    setListed(false);
  };
  const open = (chat: ChatSummary) =>
    run('open', async () => {
      const found = await api.get<Chat>(`${base}/${chat.id}`);
      setCurrent(chat);
      setMessages(found.messages);
      setListed(false);
    });
  const change = (chat: ChatSummary, part: Partial<Pick<ChatSummary, 'title' | 'archived'>>) =>
    run('change', async () => {
      const { title, archived } = { ...chat, ...part };
      const changed = await api.put<ChatSummary>(`${base}/${chat.id}`, { title, archived });
      if (current?.id === chat.id) setCurrent(changed);
      await chats.reload();
    });
  const rename = async (chat: ChatSummary) => {
    const reply = await askUser({
      title: t('chats.rename_title'),
      lines: [],
      input: { label: t('chats.name'), value: chat.title },
      confirm: t('git.rename'),
      easy: true,
    });
    if (reply && reply.text !== chat.title) await change(chat, { title: reply.text });
  };
  const setArchived = async (chat: ChatSummary, archived: boolean) => {
    if (!(await change(chat, { archived }))) return;
    notify({
      tone: 'ok',
      title: t(archived ? 'chats.archived_done' : 'chats.unarchived_done', { title: chat.title }),
      action: { label: t('common.undo'), run: () => void change(chat, { archived: !archived }) },
    });
  };
  const remove = async (chat: ChatSummary) => {
    const agreed = await confirm({
      title: t('chats.delete_title'),
      lines: [t('chats.delete_text')],
      items: [chat.title],
      confirm: t('chats.delete'),
      danger: true,
    });
    if (!agreed) return;
    await run('delete', async () => {
      await api.remove(`${base}/${chat.id}`);
      if (current?.id === chat.id) {
        setCurrent(null);
        setMessages([]);
      }
      await chats.reload();
      notify({ tone: 'ok', title: t('chats.deleted') });
    });
  };
  return {
    project,
    messages,
    question,
    setQuestion,
    answer,
    live,
    decide,
    deciding: live.asked?.answer ?? busy,
    ask,
    stop: () => running.current?.abort(),
    start,
    ideas: ['summary', 'next', 'risk'].map((name) => t(`assistant.idea_${name}`)),
    chats,
    current,
    listed,
    setListed,
    open,
    rename,
    setArchived,
    remove,
    busy: busy !== null,
  };
}

export type Assistant = ReturnType<typeof useAssistant>;
