import { useLayoutEffect, useSyncExternalStore } from 'react';
import { api } from '../api/client';
import type { Answered, Chat, ChatSummary, Consent, Project } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import { useKept } from '../lib/kept';
import { useResource } from '../lib/useResource';
import { answersFor } from './chatAnswers';
import { useChatContextLimit } from './chatContext';
import { useChatModel } from './chatModel';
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
  const { messages, current, answer, live, liveContext, listed, saved } = useSyncExternalStore(answers.subscribe, answers.read);
  const chats = useResource(`${base}:${saved}`, () => api.get<ChatSummary[]>(base));
  const model = useChatModel(project);
  const context = liveContext === undefined ? current?.context : liveContext;
  const hasContext = listed ? chats.data?.some((chat) => !!chat.context) : (context ?? current?.context) != null;
  const contextLimit = useChatContextLimit(project, model.selection, !!hasContext, saved);
  // Keep the original key for an unsent first question, also after changing views.
  const [first, setFirst] = useKept(`question:${home.id}`, '');
  const [drafts, setDrafts] = useKept<Record<string, string>>(`follow-ups:${home.id}`, {});
  const question = current ? drafts[current.id] ?? '' : first;
  const update = (id: string, change: (old: string) => string) => setDrafts((old) => {
    const next = { ...old, [id]: change(old[id] ?? '') };
    if (!next[id]) delete next[id];
    return next;
  });
  const draft = (change: (old: string) => string) => current ? update(current.id, change) : setFirst(change);
  // A follow-up typed during the first answer belongs to the id that answer brings back.
  const created = (id: string, untouched: string) => setFirst((next) => {
    if (next === untouched) return next;
    if (next) update(id, () => next);
    return '';
  });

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
    listed ? Promise.resolve() : answers.ask({
      text,
      policy: home.ai_policy,
      target: current?.id ?? null,
      draft,
      created,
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
    run('open', () => answers.open(() => api.get<Chat>(`${base}/${chat.id}`)));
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
      update(chat.id, () => '');
      answers.removed(chat.id);
      await chats.reload();
      notify({ tone: 'ok', title: t('chats.deleted') });
    });
  };
  return {
    project,
    messages,
    question: listed ? '' : question,
    setQuestion: (value: string) => draft(() => value),
    answer,
    live,
    context,
    contextLimit,
    model,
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
