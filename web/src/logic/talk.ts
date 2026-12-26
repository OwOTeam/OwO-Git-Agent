import { useEffect, useState } from 'react';
import { api } from '../api/client';
import type { CardSource, Project, TalkPage } from '../api/types';
import { useI18n } from '../i18n';
import { toClipboard } from '../lib/clipboard';
import { reaches, spotOf } from '../lib/talkSpot';
import { useResource } from '../lib/useResource';
import { resumeCommand } from './cardWords';
import { useAction, useShell } from './shell';
import { mayRead } from './talkSources';
import { useTools } from './tools';

const place = (project: Project, source: CardSource) =>
  `/projects/${project.id}/board/talks/${source.agent}/${encodeURIComponent(source.talk)}`;

/** Going on with a conversation where it was held: this program only reads. */
export function useOpenTalk(project: Project) {
  const { t } = useI18n();
  const { ask, notify, settings } = useShell();
  const { busy, run } = useAction();
  const tools = useTools();
  // A card can stay after the user took the permission back.
  const allowed = (source: CardSource) => {
    const may = mayRead(settings, source.agent);
    if (!may) tools.open({ kind: 'consent' });
    return may;
  };
  const read = (source: CardSource, { toWords = false, ofHelper = false } = {}) => {
    if (allowed(source)) tools.open({ kind: 'talk', project, source, toWords, ofHelper });
  };
  const copy = async (source: CardSource) => {
    await toClipboard(resumeCommand(source));
    notify({ tone: 'ok', title: t('board.resume_copied') });
  };
  const open = async (source: CardSource) => {
    const answer = await ask({
      title: t('talk.open_title'),
      lines: [t('talk.open_text')],
      items: [source.title || t('board.untitled')],
      options: [
        ...(source.agent === 'claude' ? [{ id: 'app', label: t('talk.in_app'), hint: t('talk.in_app_hint') }] : []),
        { id: 'read', label: t('talk.read'), hint: t('talk.read_hint') },
        { id: 'copy', label: t('talk.copy'), hint: resumeCommand(source) },
      ],
      confirm: t('common.next'),
      easy: true,
    });
    if (!answer) return;
    if (answer.option === 'read') read(source);
    else if (answer.option === 'copy') await copy(source);
    else if (allowed(source)) {
      await run('open', async () => {
        await api.post(`${place(project, source)}/open`);
        notify({ tone: 'info', title: t('talk.opened') });
      });
    }
  };
  return { open, read, copy, busy: busy !== null };
}

/** So many messages at once, while the words of a card are looked for. */
const MANY = 200;

/** The messages of a conversation, from the end backwards. */
export function useTalk(project: Project, source: CardSource, toWords = false) {
  const { busy, run } = useAction();
  const base = place(project, source);
  const latest = useResource(base, () => api.get<TalkPage>(base));
  const [earlier, setEarlier] = useState<TalkPage | null>(null);
  const first = earlier?.first ?? latest.data?.first ?? 0;
  const messages = [...(earlier?.messages ?? []), ...(latest.data?.messages ?? [])];
  const load = (limit?: number) =>
    run(
      'earlier',
      async () => {
        const page = await api.get<TalkPage>(base, limit ? { before: first, limit } : { before: first });
        setEarlier({ ...page, messages: [...page.messages, ...(earlier?.messages ?? [])] });
      },
      !limit,
    );
  // Once the words were found, more earlier messages must not move the page again.
  const [isLooking, setLooking] = useState(toWords);
  const isLoaded = latest.data !== undefined && latest.data !== null;
  const isThere = isLoaded && reaches({ messages, first }, source.at);
  useEffect(() => {
    if (!isLooking || !isLoaded || busy) return;
    if (isThere) {
      setLooking(false);
      return;
    }
    // If it cannot be loaded, the end of the conversation is better than nothing.
    void load(MANY).then((done) => done || setLooking(false));
  });
  return {
    latest,
    messages,
    isLooking,
    /** Position of the message with the words of the card, or -1. */
    spot: toWords && isThere ? spotOf(messages, source) : -1,
    /** Messages that are not loaded yet. */
    before: first,
    busy: busy !== null,
    loadEarlier: () => load(),
  };
}
