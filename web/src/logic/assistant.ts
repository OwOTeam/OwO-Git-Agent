import { useLayoutEffect, useSyncExternalStore } from 'react';
import { api } from '../api/client';
import type { Answered, Chat, ChatSummary, Consent, Project } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import { useKept } from '../lib/kept';
import { useResource } from '../lib/useResource';
import { answersFor } from './chatAnswers';
import { chatNotices } from './openAssistant';
import { useAction, useShell } from './shell';
import { useFamily } from './trees';

export type { Live } from './chatAnswers';

/** Questions about the project. The model looks things up by itself, and asks before it does anything. */
export function useAssistant(project: Project) {
  const { t, language } = useI18n();
  const { assist, ask: askUser, confirm, fail, notify, dismiss } = useShell();
  const { busy, run } = useAction();
  const home = useFamily().home(project);
  const base = `/projects/${home.id}/chats`;
  const answers = answersFor(home.id);
  const { messages, current, answer, live, listed, saved } = useSyncExternalStore(answers.subscribe, answers.read);
  const chats = useResource(`${base}:${saved}`, () => api.get<ChatSummary[]>(base));
  const [question, setQuestion] = useKept(`question:${home.id}`, '');

  useLayoutEffect(() => {
    const see = () => answers.visible(!document.hidden);
    see();
    document.addEventListener('visibilitychange', see);
    return () => {
      document.removeEventListener('visibilitychange', see);
      answers.visible(false);
    };
  }, [answers]);

  const ask = (text: string) =>
    answers.ask({
      text,
      policy: home.ai_policy,
      draft: setQuestion,
      write: (chat, show, signal, hear) =>
        assist<Answered>(project, 'chat', { chat, text: text.trim(), language }, show, signal, hear),
      changed: () => void announce(project.id),
      ...chatNotices(home, project.id, t, { notify, dismiss, fail }),
    });

  const decide = (consent: Consent) => {
    const { asked } = live;
    if (!asked || asked.answer) return Promise.resolve(false);
    return run(consent, () => answers.decide(asked.id, consent, () => api.post(`/chat-questions/${asked.id}`, { consent })));
  };
  const open = (chat: ChatSummary) =>
    run('open', () => answers.open(chat, async () => (await api.get<Chat>(`${base}/${chat.id}`)).messages));
  const change = (chat: ChatSummary, part: Partial<Pick<ChatSummary, 'title' | 'archived'>>) =>
    run('change', async () => {
      const { title, archived } = { ...chat, ...part };
      const changed = await api.put<ChatSummary>(`${base}/${chat.id}`, { title, archived });
      answers.changed(changed);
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
      answers.removed(chat.id);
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
    deciding: live.asked?.answer ?? null,
    ask,
    stop: answers.stop,
    start: answers.start,
    ideas: ['summary', 'next', 'risk'].map((name) => t(`assistant.idea_${name}`)),
    chats,
    current,
    listed,
    setListed: answers.setListed,
    open,
    rename,
    setArchived,
    remove,
    busy: busy !== null,
  };
}

export type Assistant = ReturnType<typeof useAssistant>;
