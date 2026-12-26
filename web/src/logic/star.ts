import { useEffect } from 'react';
import { api, toApiError } from '../api/client';
import { useI18n } from '../i18n';
import { askLater, ENOUGH, isTimeToAsk, neverAsk, onDeed } from '../lib/deeds';
import { useResource } from '../lib/useResource';
import { useGuide } from './guide';
import { useAction, useShell } from './shell';
import { useTools } from './tools';

/** `null` without a sign-in. */
interface Known {
  starred: boolean | null;
}
const read = () => api.get<Known>('/github/star');

/** Then only the page of GitHub helps. */
const ELSEWHERE = ['github_signed_out', 'github_token_rejected', 'github_refused'] as const;
export type StarProblem = (typeof ELSEWHERE)[number];
const elsewhere = (error: unknown) => ELSEWHERE.find((code) => code === toApiError(error).code);

/** A star for this program: with one click for whoever is signed in, and on the page of GitHub for the others. */
function useGiving() {
  const { t } = useI18n();
  const { notify } = useShell();
  const { open } = useTools();
  const { busy, run } = useAction();
  return {
    busy: busy !== null,
    give: (on: boolean, done: () => unknown, byItself = false) =>
      run('star', async () => {
        try {
          await (on ? api.put('/github/star', undefined) : api.remove('/github/star'));
        } catch (error) {
          const problem = elsewhere(error);
          if (!problem) throw error;
          return open({ kind: 'star', problem, byItself });
        }
        neverAsk();
        await done();
        notify(on ? { tone: 'ok', title: t('star.thanks') } : { tone: 'info', title: t('star.taken_back') });
      }),
  };
}

/** The button that is always there. */
export function useStar() {
  const { busy, give } = useGiving();
  const known = useResource('star', read);
  const starred = known.data?.starred === true;
  // Twice in a row would take it back again.
  return { starred, busy, change: () => void (busy || give(!starred, known.reload)) };
}

/** The window. Closing it without an answer only puts the question off. */
export function useStarWindow(byItself: boolean) {
  const { close } = useTools();
  const { openSettings } = useShell();
  const { busy, give } = useGiving();
  const answer = () => {
    neverAsk();
    close();
  };
  return {
    busy,
    give: () => give(true, close, byItself),
    /** Whoever goes there has understood the question. */
    leaves: neverAsk,
    answer,
    signIn: () => {
      close();
      openSettings('signing');
    },
    close: () => {
      if (byItself) askLater();
      close();
    },
  };
}

/** Somebody writes, and a window would take the keyboard away. */
function isWriting() {
  const at = document.activeElement;
  // The editor for code is in a root of its own.
  return !!at && (at.shadowRoot !== null || at.matches('textarea, [contenteditable], input:not([type=checkbox], [type=radio])'));
}

/** Asks for a star once the program was of use. Never whoever has given one. */
export function StarPrompt() {
  const { open } = useTools();
  const { page } = useGuide();
  useEffect(() => {
    if (page !== null) return;
    let timer = 0;
    let isLooking = false;
    let isGone = false;
    const look = async () => {
      if (isLooking || !isTimeToAsk()) return;
      isLooking = true;
      try {
        const { starred } = await read();
        if (starred) neverAsk();
        else wait(starred === null ? 'github_signed_out' : null);
      } catch (error) {
        const problem = elsewhere(error);
        if (problem) wait(problem);
        // Nobody knows without the internet whether there is a star already.
        else askLater(ENOUGH);
      } finally {
        isLooking = false;
      }
    };
    const wait = (problem: StarProblem | null) => {
      if (isGone) return;
      clearInterval(timer);
      timer = window.setInterval(() => {
        // Never on top of something else.
        if (document.querySelector('dialog[open]') || isWriting()) return;
        clearInterval(timer);
        if (isTimeToAsk()) open({ kind: 'star', problem, byItself: true });
      }, 400);
    };
    const stop = onDeed(() => void look());
    return () => {
      isGone = true;
      clearInterval(timer);
      stop();
    };
  }, [page, open]);
  return null;
}
